// SPDX-License-Identifier: Apache-2.0
//! Blocks and their text form: each block of a rich text has Markdown that says the same, for whoever reads and writes text (an agent).
//!
//! [`read`] makes a block only where nothing is lost: what it wrote again must read back the same and hold every letter of the source.
//! Any other piece becomes a [`RAW`] element that holds its exact characters. [`write`] chooses the plainest form that reads back right.
//!
//! What text cannot say (alignment, width, a diagram's theme) is left out of it: whoever puts a text in place of a block keeps those.
use pulldown_cmark::{Alignment, CodeBlockKind, Event, Options, Parser, Tag};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::ops::Range;

/// The number of this form of a body; it stands around every kept list of blocks.
pub const FORMAT: i64 = 1;
pub const IMAGE: &str = "@nuah/editor-image/image";
pub const DIAGRAM: &str = "@nuah/mermaid/diagram";
/// Markdown that no other block can hold without a loss.
pub const RAW: &str = "@nuah/editor-basic/markdown";
const TONES: [&str; 4] = ["info", "tip", "warning", "danger"];
/// Nested deeper than this it stays as it was written.
const DEPTH: usize = 20;

/// One block read from Markdown. `source` is the exact text it came from, when [`write`] would choose other signs.
#[derive(Debug, Clone, PartialEq)]
pub struct Read {
    pub node: Value,
    pub source: Option<String>,
}

/// A block's id: `b` and 8 letters or digits, the same for the same seed.
pub fn new_id(seed: &str) -> String {
    let h = Sha256::digest(seed.as_bytes());
    let mut n = u64::from_be_bytes(h[..8].try_into().unwrap_or_default());
    let mut id = String::from("b");
    for _ in 0..8 {
        id.push(char::from(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]));
        n /= 36;
    }
    id
}

/// Whether a link may lead there: the web, mail, an anchor or a place beside the document; never code.
pub fn safe_url(u: &str) -> bool {
    let u: String = u.chars().filter(|c| !c.is_control() && !c.is_whitespace()).collect();
    match u.find([':', '/', '?', '#']) {
        Some(i) if u[i..].starts_with(':') => matches!(u[..i].to_ascii_lowercase().as_str(), "http" | "https" | "mailto"),
        _ => !u.is_empty(),
    }
}

fn element(kind: &str, data: Value, says: &str) -> Value {
    let plugin = kind.rsplit_once('/').map_or("", |(p, _)| p);
    json!({"type": "element", "attrs": {"kind": kind, "v": 1, "plugin": plugin, "data": data, "fallback": {"text": says}}})
}

// --- reading ---

type Events<'a> = [(Event<'a>, Range<usize>)];

fn events(text: &str) -> Vec<(Event<'_>, Range<usize>)> {
    Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS).into_offset_iter().collect()
}

/// The blocks of a text, in order. The ids come from `seed` and the place, so the same text and seed always give the same ones. Without
/// `pictures` a picture stays raw: in a text from before, nobody checked that its file is there.
pub fn read(text: &str, seed: &str, pictures: bool) -> Vec<Read> {
    let text = text.replace("\r\n", "\n");
    let mut out: Vec<Read> = vec![];
    let raw = |s: &str, out: &mut Vec<Read>| {
        let s = s.trim_matches('\n').trim_end();
        if !s.trim().is_empty() {
            out.push(Read { node: element(RAW, json!({"source": s}), s.lines().next().unwrap_or("")), source: None });
        }
    };
    // what stands between two lines of --- at the very beginning tells about the document
    let mut from = 0;
    if text.starts_with("---\n") && text[4..].lines().next().is_some_and(|l| l.contains(':') && !l.starts_with('#')) {
        if let Some(end) = text[3..].find("\n---\n").map(|e| e + 7).or_else(|| text.ends_with("\n---").then_some(text.len())).filter(|e| *e > 7) {
            raw(&text[..end], &mut out);
            from = end;
        }
    }
    let body = &text[from..];
    let all = events(body);
    let (mut at, mut i) = (0, 0);
    while i < all.len() {
        let mut depth = 0i32;
        let mut j = i;
        loop {
            match &all[j].0 {
                Event::Start(_) => depth += 1,
                Event::End(_) => depth -= 1,
                _ => {}
            }
            j += 1;
            if depth <= 0 || j == all.len() {
                break;
            }
        }
        let r = &all[i].1;
        // the exact piece begins where its line does
        let line = body[..r.start].rfind('\n').map_or(0, |n| n + 1).max(at);
        let start = if body[line..r.start].trim().is_empty() { line } else { r.start };
        // what no block holds (the address of a link that is named elsewhere)
        raw(&body[at..start], &mut out);
        let exact = body[start..r.end].trim_end_matches('\n');
        at = r.end;
        match block(&all[i..j], body, pictures) {
            Some(node) => {
                let said = write(&node);
                let back = whole(&said, pictures);
                if back.is_some_and(|b| same(&b, &node)) && letters(exact, node["type"] == "paragraph") == letters(&said, node["type"] == "paragraph") {
                    out.push(Read { node, source: (said != exact).then(|| exact.to_string()) });
                } else {
                    raw(exact, &mut out);
                }
            }
            None => raw(exact, &mut out),
        }
        i = j;
    }
    raw(&body[at..], &mut out);
    let mut seen = std::collections::HashSet::new();
    for (n, r) in out.iter_mut().enumerate() {
        let mut id = new_id(&format!("{seed}\n{n}"));
        while !seen.insert(id.clone()) {
            id = new_id(&format!("{id}\n{seed}\n{n}"));
        }
        r.node["attrs"]["blockId"] = json!(id);
    }
    out
}

/// The one block a text is; nothing when it is more, less, or holds what no block can.
fn whole(text: &str, pictures: bool) -> Option<Value> {
    let all = events(text);
    let mut depth = 0i32;
    for (n, (e, _)) in all.iter().enumerate() {
        match e {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
        if depth == 0 && n + 1 < all.len() {
            return None;
        }
    }
    block(&all, text, pictures)
}

struct Reader<'e, 'a> {
    all: &'e Events<'a>,
    at: usize,
    text: &'e str,
    pictures: bool,
    depth: usize,
}

fn block(all: &Events, text: &str, pictures: bool) -> Option<Value> {
    if all.is_empty() {
        return None;
    }
    Reader { all, at: 0, text, pictures, depth: 0 }.block()
}

fn with(marks: &[Value], m: Value) -> Vec<Value> {
    let mut out = marks.to_vec();
    if !out.iter().any(|x| x["type"] == m["type"]) {
        out.push(m);
    }
    out
}

fn paragraph(content: Vec<Value>) -> Value {
    if content.is_empty() { json!({"type": "paragraph"}) } else { json!({"type": "paragraph", "content": content}) }
}

/// The mark that a tag in the text stands for.
fn tag_mark(name: &str) -> Option<&'static str> {
    Some(match name {
        "b" | "strong" => "bold",
        "i" | "em" => "italic",
        "s" | "del" => "strike",
        "u" => "underline",
        "mark" => "highlight",
        _ => return None,
    })
}

impl<'a> Reader<'_, 'a> {
    fn peek(&self) -> Option<&Event<'a>> {
        self.all.get(self.at).map(|e| &e.0)
    }
    fn next(&mut self) -> Option<(Event<'a>, Range<usize>)> {
        self.at += 1;
        self.all.get(self.at - 1).cloned()
    }
    /// The blocks up to the end of what holds them.
    fn blocks(&mut self) -> Option<Vec<Value>> {
        let mut out = vec![];
        while !matches!(self.peek()?, Event::End(_)) {
            out.push(self.block()?);
        }
        self.at += 1;
        Some(out)
    }
    fn block(&mut self) -> Option<Value> {
        self.depth += 1;
        if self.depth > DEPTH {
            return None;
        }
        let (e, _) = self.next()?;
        let node = match e {
            Event::Rule => json!({"type": "horizontalRule"}),
            Event::Start(Tag::Paragraph) => {
                if let Some(Event::Start(Tag::Image { .. })) = self.peek() {
                    self.picture()?
                } else {
                    let n = finish(self.inline(&[])?);
                    self.at += 1;
                    paragraph(n)
                }
            }
            Event::Start(Tag::Heading { level, .. }) => {
                let n = finish(self.inline(&[])?);
                self.at += 1;
                let mut h = json!({"type": "heading", "attrs": {"level": level as i64}});
                if !n.is_empty() {
                    h["content"] = json!(n);
                }
                h
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let language = match kind {
                    CodeBlockKind::Fenced(l) if !l.is_empty() => Some(l.to_string()),
                    _ => None,
                };
                let mut code = String::new();
                while let (Event::Text(t), _) = self.next()? {
                    code.push_str(&t);
                }
                let code = code.strip_suffix('\n').unwrap_or(&code);
                if language.as_deref() == Some("mermaid") {
                    let says = code.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("%%")).unwrap_or("");
                    element(DIAGRAM, json!({"source": code}), says)
                } else {
                    let mut n = json!({"type": "codeBlock", "attrs": {"language": language}});
                    if !code.is_empty() {
                        n["content"] = json!([{"type": "text", "text": code}]);
                    }
                    n
                }
            }
            Event::Start(Tag::BlockQuote(_)) => self.quote()?,
            Event::Start(Tag::List(start)) => self.list(start)?,
            Event::Start(Tag::Table(align)) => self.table(&align)?,
            _ => return None,
        };
        self.depth -= 1;
        Some(node)
    }
    /// A paragraph that is one picture of ours.
    fn picture(&mut self) -> Option<Value> {
        let (Event::Start(Tag::Image { dest_url, title, .. }), _) = self.next()? else { return None };
        let file = crate::file_id(&dest_url).filter(|_| self.pictures)?.to_string();
        let mut alt = String::new();
        loop {
            match self.next()?.0 {
                Event::Text(t) => alt.push_str(&t),
                Event::End(_) => break,
                _ => return None,
            }
        }
        if !matches!(self.next()?.0, Event::End(_)) {
            return None;
        }
        let mut data = json!({"file": file, "alt": alt});
        if !title.is_empty() {
            data["caption"] = json!(title.as_ref());
        }
        Some(element(IMAGE, data, &alt))
    }
    /// A quote, or a callout or toggle: a quote whose first line begins with `[!kind]`.
    fn quote(&mut self) -> Option<Value> {
        let special = match self.all.get(self.at..self.at + 2) {
            Some([(Event::Start(Tag::Paragraph), _), (Event::Text(_), r)]) => {
                let escaped = r.start > 0 && self.text.as_bytes()[r.start - 1] == b'\\';
                let rest = &self.text[r.start..];
                (!escaped && rest.starts_with("[!")).then(|| rest[2..].split(']').next().unwrap_or("")).filter(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
            }
            _ => None,
        };
        let Some(kind) = special else {
            let content = self.blocks()?;
            return Some(if content.is_empty() { json!({"type": "blockquote", "content": [{"type": "paragraph"}]}) } else { json!({"type": "blockquote", "content": content}) });
        };
        self.at += 1;
        let mut first = joined(self.inline(&[])?);
        self.at += 1;
        let head = first.first()?["text"].as_str()?.strip_prefix(&format!("[!{kind}]"))?.to_string();
        let kind = kind.to_ascii_lowercase();
        let (mut node, head) = if kind == "toggle" {
            let open = if head.starts_with('-') { false } else if head.starts_with('+') { true } else { return None };
            (json!({"type": "toggle", "attrs": {"open": open}}), head[1..].to_string())
        } else if TONES.contains(&kind.as_str()) && !head.starts_with(['-', '+']) {
            (json!({"type": "callout", "attrs": {"tone": kind}}), head)
        } else {
            return None;
        };
        if !(head.is_empty() || head.starts_with(' ')) {
            return None;
        }
        first[0]["text"] = json!(head.trim_start());
        let rest = first.iter().position(|n| n["type"] == "soft").map(|n| first.split_off(n + 1));
        first.retain(|n| n["type"] != "soft");
        let mut content = vec![paragraph(finish(first))];
        content.extend(rest.map(|r| paragraph(finish(r))));
        content.extend(self.blocks()?);
        node["content"] = json!(content);
        Some(node)
    }
    fn list(&mut self, start: Option<u64>) -> Option<Value> {
        let (mut items, mut boxes) = (vec![], false);
        loop {
            match self.next()?.0 {
                Event::End(_) => break,
                Event::Start(Tag::Item) => {}
                _ => return None,
            }
            let mut checked = None;
            let mut content = vec![];
            loop {
                match self.peek()? {
                    Event::End(_) => break,
                    Event::TaskListMarker(on) => {
                        checked = Some(*on);
                        self.at += 1;
                    }
                    // the box stands inside the first paragraph of an item that has several
                    Event::Start(Tag::Paragraph) if matches!(self.all.get(self.at + 1), Some((Event::TaskListMarker(_), _))) => {
                        let Some((Event::TaskListMarker(on), _)) = self.all.get(self.at + 1) else { return None };
                        checked = Some(*on);
                        self.at += 2;
                        content.push(paragraph(finish(self.inline(&[])?)));
                        self.at += 1;
                    }
                    Event::Start(t) if !inline_tag(t) => content.push(self.block()?),
                    Event::Rule => content.push(self.block()?),
                    _ => {
                        let before = self.at;
                        content.push(paragraph(finish(self.inline(&[])?)));
                        if self.at == before {
                            return None;
                        }
                    }
                }
            }
            self.at += 1;
            if content.first().is_none_or(|c| c["type"] != "paragraph") {
                content.insert(0, json!({"type": "paragraph"}));
            }
            boxes |= checked.is_some();
            items.push(match checked {
                Some(on) => json!({"type": "taskItem", "attrs": {"checked": on}, "content": content}),
                None => json!({"type": "listItem", "content": content}),
            });
        }
        match (start, boxes) {
            (Some(_), true) => None,
            (Some(n), false) => Some(json!({"type": "orderedList", "attrs": {"start": n}, "content": items})),
            (None, true) => Some(json!({"type": "taskList", "content": items})),
            (None, false) => Some(json!({"type": "bulletList", "content": items})),
        }
    }
    fn table(&mut self, align: &[Alignment]) -> Option<Value> {
        let side = |n: usize| match align.get(n) {
            Some(Alignment::Left) => json!("left"),
            Some(Alignment::Center) => json!("center"),
            Some(Alignment::Right) => json!("right"),
            _ => Value::Null,
        };
        let mut rows = vec![];
        loop {
            let kind = match self.next()?.0 {
                Event::End(_) => break,
                Event::Start(Tag::TableHead) => "tableHeader",
                Event::Start(Tag::TableRow) => "tableCell",
                _ => return None,
            };
            let mut cells = vec![];
            while let (Event::Start(Tag::TableCell), _) = self.next()? {
                let n = finish(self.inline(&[])?);
                self.at += 1;
                let mut c = json!({"type": kind, "attrs": {"align": side(cells.len())}});
                if !n.is_empty() {
                    c["content"] = json!(n);
                }
                cells.push(c);
            }
            rows.push(json!({"type": "tableRow", "content": cells}));
        }
        // Markdown has no table without a header, so an empty one stands for none
        let empty = |r: &Value| kids(r).iter().all(|c| kids(c).is_empty());
        if rows.first().is_some_and(empty) && !rows.iter().all(empty) {
            rows.remove(0);
        }
        Some(json!({"type": "table", "content": rows}))
    }
    /// The words up to the end of what holds them (which stays to be read), or up to a block. Line ends stay as `soft`, and signs of a
    /// highlight as `==`, for [`finish`].
    fn inline(&mut self, marks: &[Value]) -> Option<Vec<Value>> {
        let mut out: Vec<Value> = vec![];
        let mut tags: Vec<&'static str> = vec![];
        self.depth += 1;
        if self.depth > DEPTH + 4 {
            return None;
        }
        loop {
            let mut now = marks.to_vec();
            for t in &tags {
                now = with(&now, json!({"type": t}));
            }
            let put = |out: &mut Vec<Value>, t: &str, marks: &[Value]| {
                if !t.is_empty() {
                    out.push(json!({"type": "text", "text": t, "marks": marks}));
                }
            };
            match self.peek()?.clone() {
                Event::End(_) => break,
                Event::Start(t) if !inline_tag(&t) => break,
                Event::Rule => break,
                Event::Text(t) => {
                    let r = self.all[self.at].1.clone();
                    self.at += 1;
                    let escaped = r.start > 0 && self.text.as_bytes()[r.start - 1] == b'\\';
                    let mut from = 0;
                    let b = t.as_bytes();
                    let mut i = if escaped { 1 } else { 0 };
                    while i < b.len() {
                        if b[i] != b'=' {
                            i += 1;
                            continue;
                        }
                        let end = i + b[i..].iter().take_while(|c| **c == b'=').count();
                        if end - i == 2 {
                            put(&mut out, &t[from..i], &now);
                            out.push(json!({"type": "==", "text": "==", "marks": now}));
                            from = end;
                        }
                        i = end;
                    }
                    put(&mut out, &t[from..], &now);
                }
                Event::Code(t) => {
                    self.at += 1;
                    put(&mut out, &t, &with(&now, json!({"type": "code"})));
                }
                Event::SoftBreak => {
                    self.at += 1;
                    out.push(json!({"type": "soft"}));
                }
                Event::HardBreak => {
                    self.at += 1;
                    out.push(json!({"type": "hardBreak"}));
                }
                Event::InlineHtml(h) => {
                    self.at += 1;
                    let name = h.trim_start_matches(['<', '/']).trim_end_matches(['>', '/', ' ']).to_ascii_lowercase();
                    if name == "br" && !h.starts_with("</") {
                        out.push(json!({"type": "hardBreak"}));
                    } else if h.starts_with("</") {
                        if tags.pop() != Some(tag_mark(&name)?) {
                            return None;
                        }
                    } else {
                        tags.push(tag_mark(&name)?);
                    }
                }
                Event::Start(t) => {
                    self.at += 1;
                    let m = match t {
                        Tag::Emphasis => json!({"type": "italic"}),
                        Tag::Strong => json!({"type": "bold"}),
                        Tag::Strikethrough => json!({"type": "strike"}),
                        Tag::Link { link_type, dest_url, title, .. } if title.is_empty() && safe_url(&dest_url) => {
                            let mail = link_type == pulldown_cmark::LinkType::Email;
                            json!({"type": "link", "attrs": {"href": if mail { format!("mailto:{dest_url}") } else { dest_url.to_string() }}})
                        }
                        _ => return None,
                    };
                    out.extend(self.inline(&with(&now, m))?);
                    if !matches!(self.next()?.0, Event::End(_)) {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        self.depth -= 1;
        tags.is_empty().then_some(out)
    }
}

fn inline_tag(t: &Tag) -> bool {
    matches!(t, Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. })
}

/// Text that stands side by side with the same marks is one piece.
fn joined(nodes: Vec<Value>) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for n in nodes {
        if let Some(l) = out.last_mut().filter(|l| l["type"] == "text" && n["type"] == "text" && l["marks"] == n["marks"]) {
            l["text"] = json!(format!("{}{}", l["text"].as_str().unwrap_or(""), n["text"].as_str().unwrap_or("")));
        } else {
            out.push(n);
        }
    }
    out
}

/// The words as a block keeps them: highlights found, line ends made spaces, addresses made links, marks in the order of their names.
fn finish(mut nodes: Vec<Value>) -> Vec<Value> {
    let edge = |n: Option<&Value>, first: bool| {
        n.is_some_and(|n| match n["type"].as_str() {
            Some("text") => {
                let t = n["text"].as_str().unwrap_or("");
                if first { t.chars().next() } else { t.chars().last() }.is_some_and(|c| !c.is_whitespace())
            }
            _ => false,
        })
    };
    let mut open: Option<usize> = None;
    for i in 0..nodes.len() {
        if nodes[i]["type"] != "==" {
            continue;
        }
        match open {
            Some(o) if i > o + 1 && edge(nodes.get(i - 1), false) => {
                for n in &mut nodes[o + 1..i] {
                    if n["type"] == "text" {
                        n["marks"] = json!(with(n["marks"].as_array().map_or(&[], |m| m), json!({"type": "highlight"})));
                    }
                }
                nodes[o] = json!({"type": "none"});
                nodes[i] = json!({"type": "none"});
                open = None;
            }
            _ => open = edge(nodes.get(i + 1), true).then_some(i),
        }
    }
    nodes.retain(|n| n["type"] != "none" && !(n["type"] == "text" && n["text"] == ""));
    for n in &mut nodes {
        if n["type"] == "==" {
            n["type"] = json!("text");
        } else if n["type"] == "soft" {
            *n = json!({"type": "text", "text": " ", "marks": []});
        }
        if let Some(m) = n.get_mut("marks").and_then(Value::as_array_mut) {
            m.sort_by(|a, b| a["type"].as_str().cmp(&b["type"].as_str()));
        }
    }
    // a line end inside marked words does not part them
    for i in 1..nodes.len().max(1) - 1 {
        if nodes[i]["text"] == " " && nodes[i]["marks"] == json!([]) && nodes[i - 1]["type"] == "text" && nodes[i - 1]["marks"] == nodes[i + 1]["marks"] {
            nodes[i]["marks"] = nodes[i - 1]["marks"].clone();
        }
    }
    let mut nodes = joined(nodes);
    for i in 0..nodes.len() {
        if nodes[i]["type"] != "text" || nodes[i]["marks"].as_array().is_some_and(|m| m.iter().any(|m| m["type"] == "code")) {
            continue;
        }
        let mut t = nodes[i]["text"].as_str().unwrap_or("");
        if i > 0 && nodes[i - 1]["type"] == "hardBreak" {
            t = t.trim_start_matches([' ', '\t']);
        }
        if nodes.get(i + 1).is_some_and(|n| n["type"] == "hardBreak") {
            t = t.trim_end_matches([' ', '\t']);
        }
        nodes[i]["text"] = json!(t);
    }
    nodes.retain(|n| n["text"] != "");
    let mut out = vec![];
    for n in nodes {
        let marks = n["marks"].as_array().cloned().unwrap_or_default();
        if n["type"] != "text" || marks.iter().any(|m| m["type"] == "link" || m["type"] == "code") {
            out.push(n);
            continue;
        }
        let mut t = n["text"].as_str().unwrap_or("");
        while let Some((from, to)) = address(t) {
            for (piece, link) in [(&t[..from], false), (&t[from..to], true)] {
                if !piece.is_empty() {
                    let m = if link { with(&marks, json!({"type": "link", "attrs": {"href": piece}})) } else { marks.clone() };
                    out.push(json!({"type": "text", "text": piece, "marks": m}));
                }
            }
            t = &t[to..];
        }
        if !t.is_empty() {
            out.push(json!({"type": "text", "text": t, "marks": marks}));
        }
    }
    for n in &mut out {
        if let Some(m) = n.get_mut("marks").and_then(Value::as_array_mut) {
            m.sort_by(|a, b| a["type"].as_str().cmp(&b["type"].as_str()));
            if m.is_empty() {
                n.as_object_mut().map(|o| o.remove("marks"));
            }
        }
    }
    out
}

/// Where the first web address in a text stands. A sign that ends a sentence is not part of it.
fn address(t: &str) -> Option<(usize, usize)> {
    let mut from = 0;
    loop {
        let at = from + ["https://", "http://"].iter().filter_map(|p| t[from..].find(p)).min()?;
        let begins = t[..at].chars().last().is_none_or(|c| !c.is_alphanumeric());
        let mut end = at + t[at..].find(|c: char| c.is_whitespace() || c == '<' || c == '>' || c == '"').unwrap_or(t.len() - at);
        while let Some(c) = t[at..end].chars().last().filter(|c| ".,;:!?'*_~|`]".contains(*c) || (*c == ')' && t[at..end].matches(')').count() > t[at..end].matches('(').count())) {
            end -= c.len_utf8();
        }
        let head = t[at..].find("//").map_or(0, |n| n + 2);
        if begins && end > at + head {
            return Some((at, end));
        }
        from = at + head;
    }
}

/// Every letter and digit, in order: what a change of form must never lose. Tags that stand for a mark, the numbers of a list and the
/// signs for `<`, `>` and `&` are form. In a `plain` paragraph a number belongs to the words.
fn letters(s: &str, plain: bool) -> String {
    let mut out = String::new();
    for line in s.split('\n') {
        let mut l = line.trim_start_matches([' ', '\t', '>', '-', '*', '+']);
        let digits = l.len() - l.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if !plain && digits > 0 && l[digits..].starts_with(['.', ')']) && l[digits + 1..].chars().next().is_none_or(char::is_whitespace) {
            l = &l[digits + 1..];
        }
        let l = l.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
        let mut rest = l.as_str();
        while let Some(at) = rest.find('<') {
            out.extend(rest[..at].chars().filter(|c| c.is_alphanumeric()));
            rest = &rest[at + 1..];
            let name = rest.split('>').next().unwrap_or("").trim_matches(['/', ' ']).to_ascii_lowercase();
            if name == "br" || tag_mark(&name).is_some() {
                rest = rest.split_once('>').map_or("", |(_, r)| r);
            }
        }
        out.extend(rest.chars().filter(|c| c.is_alphanumeric()));
    }
    // `[!TIP]` and `[!tip]` are one kind
    if s.trim_start().starts_with("> [!") { out.to_lowercase() } else { out }
}

/// Whether two blocks say the same. Marks on a space do not count, nor does the link that an address is by itself.
fn same(a: &Value, b: &Value) -> bool {
    let (ka, kb) = (kids(a), kids(b));
    let words = |k: &[Value]| k.iter().any(|n| matches!(n["type"].as_str(), Some("text" | "hardBreak")));
    let attrs = |v: &Value| {
        let mut o = v["attrs"].as_object().cloned().unwrap_or_default();
        o.retain(|k, v| k != "blockId" && !v.is_null());
        o
    };
    a["type"] == b["type"] && attrs(a) == attrs(b)
        && if words(ka) || words(kb) { chars(ka) == chars(kb) } else { ka.len() == kb.len() && ka.iter().zip(kb).all(|(x, y)| same(x, y)) }
}

fn kids(n: &Value) -> &[Value] {
    n["content"].as_array().map_or(&[], |c| c)
}

/// Words as single letters with their marks.
fn chars(nodes: &[Value]) -> Vec<(char, String)> {
    let mut out: Vec<(char, String)> = vec![];
    for n in nodes {
        if n["type"] == "hardBreak" {
            while out.last().is_some_and(|(c, _)| *c == ' ') {
                out.pop();
            }
            out.push(('\n', String::new()));
            continue;
        }
        if n["type"] != "text" {
            out.push(('\0', n.to_string()));
            continue;
        }
        let t = n["text"].as_str().unwrap_or("");
        let mut m: Vec<String> = n["marks"].as_array().into_iter().flatten().filter(|m| !(m["type"] == "link" && m["attrs"]["href"] == t)).map(Value::to_string).collect();
        m.sort();
        let m = m.join("");
        for c in t.chars() {
            let space = c.is_whitespace() && !m.contains("\"code\"");
            if space && out.last().is_none_or(|(c, _)| *c == '\n') {
                continue;
            }
            out.push((if space { ' ' } else { c }, if space { String::new() } else { m.clone() }));
        }
    }
    while out.last().is_some_and(|(c, _)| *c == ' ') {
        out.pop();
    }
    out
}

// --- writing ---

/// Where words stand: that decides which signs they must not begin with, and how a line ends.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Paragraph,
    Heading,
    Cell,
    Item,
    Task,
    Quote,
    Title,
}

/// The Markdown that says what a block says.
pub fn write(n: &Value) -> String {
    let all = |k: &[Value]| k.iter().map(write).collect::<Vec<_>>().join("\n\n");
    match n["type"].as_str().unwrap_or("") {
        "paragraph" => words(kids(n), Place::Paragraph),
        "heading" => format!("{} {}", "#".repeat(n["attrs"]["level"].as_u64().unwrap_or(1).clamp(1, 6) as usize), words(kids(n), Place::Heading)).trim_end().to_string(),
        "horizontalRule" => "---".into(),
        "codeBlock" => fence(n["attrs"]["language"].as_str().unwrap_or(""), &plain(n)),
        "blockquote" => {
            let k = kids(n);
            let first = k.first().filter(|f| f["type"] == "paragraph").map(|f| words(kids(f), Place::Quote));
            quoted(&first.into_iter().chain(k.iter().skip(usize::from(k.first().is_some_and(|f| f["type"] == "paragraph"))).map(write)).collect::<Vec<_>>().join("\n\n"))
        }
        "callout" | "toggle" => {
            let k = kids(n);
            let titled = k.first().is_some_and(|f| f["type"] == "paragraph");
            let kind = if n["type"] == "callout" {
                format!("[!{}]", n["attrs"]["tone"].as_str().unwrap_or("info"))
            } else {
                format!("[!toggle]{}", if n["attrs"]["open"] == false { "-" } else { "+" })
            };
            let title = if titled { words(kids(&k[0]), Place::Title) } else { String::new() };
            let rest = &k[usize::from(titled)..];
            let gap = match rest.first() {
                None => "",
                Some(f) if f["type"] == "paragraph" => "\n",
                Some(_) => "\n\n",
            };
            quoted(&format!("{}{gap}{}", format!("{kind} {title}").trim_end(), all(rest)))
        }
        "bulletList" | "orderedList" | "taskList" => list(n),
        "table" => table(n),
        "element" | "elementInline" => {
            let (a, d) = (&n["attrs"], &n["attrs"]["data"]);
            match a["kind"].as_str().unwrap_or("") {
                RAW => d["source"].as_str().unwrap_or("").to_string(),
                DIAGRAM => fence("mermaid", d["source"].as_str().unwrap_or("")),
                IMAGE => {
                    let put = |s: &str, ends: &[char]| {
                        s.split_whitespace().collect::<Vec<_>>().join(" ").chars().flat_map(|c| [(c == '\\' || c == '`' || c == '<' || c == '&' || c == '*' || c == '_' || ends.contains(&c)).then_some('\\'), Some(c)]).flatten().collect::<String>()
                    };
                    let caption = d["caption"].as_str().filter(|c| !c.trim().is_empty()).map(|c| format!(" \"{}\"", put(c, &['"']))).unwrap_or_default();
                    format!("![{}](/files/{}{caption})", put(d["alt"].as_str().unwrap_or(""), &['[', ']']), d["file"].as_str().unwrap_or(""))
                }
                k => format!("[element {k}: {}]", a["fallback"]["text"].as_str().unwrap_or("")),
            }
        }
        "" => String::new(),
        t => format!("[{t}: {}]", crate::text_of(n)),
    }
}

fn plain(n: &Value) -> String {
    kids(n).iter().filter_map(|t| t["text"].as_str()).collect()
}

/// The longest run of a sign in a text.
fn run(s: &str, sign: char) -> usize {
    s.split(|c| c != sign).map(str::len).max().unwrap_or(0)
}

fn fence(language: &str, code: &str) -> String {
    // only a line that begins with the sign could end it
    let long = code.lines().map(|l| l.trim_start()).map(|l| l.len() - l.trim_start_matches('`').len()).max().unwrap_or(0);
    let f = "`".repeat(long.max(2) + 1);
    if code.is_empty() { format!("{f}{language}\n{f}") } else { format!("{f}{language}\n{code}\n{f}") }
}

fn quoted(s: &str) -> String {
    s.split('\n').map(|l| if l.is_empty() { ">".to_string() } else { format!("> {l}") }).collect::<Vec<_>>().join("\n")
}

fn list(n: &Value) -> String {
    let tight = |b: &Value| match b["type"].as_str() {
        Some("bulletList" | "taskList" | "codeBlock" | "blockquote") => true,
        Some("orderedList") => b["attrs"]["start"].as_u64().unwrap_or(1) == 1,
        _ => false,
    };
    let gap = if kids(n).iter().all(|i| kids(i).iter().skip(1).all(tight)) { "\n" } else { "\n\n" };
    let first = n["attrs"]["start"].as_u64().unwrap_or(1);
    let items: Vec<String> = kids(n).iter().enumerate().map(|(at, item)| {
        let task = item["type"] == "taskItem";
        let sign = if n["type"] == "orderedList" { format!("{}. ", first + at as u64) } else { "- ".to_string() };
        let mark = if task { if item["attrs"]["checked"] == true { "[x] " } else { "[ ] " } } else { "" };
        let inner: Vec<String> = kids(item).iter().enumerate().map(|(k, b)| if k == 0 && b["type"] == "paragraph" { words(kids(b), if task { Place::Task } else { Place::Item }) } else { write(b) }).collect();
        let pad = " ".repeat(sign.len());
        let body = inner.join(gap);
        let lines: Vec<String> = body.split('\n').enumerate().map(|(k, l)| if k == 0 || l.is_empty() { l.to_string() } else { format!("{pad}{l}") }).collect();
        format!("{sign}{mark}{}", lines.join("\n"))
    }).collect();
    items.join(gap)
}

fn table(n: &Value) -> String {
    let rows: Vec<String> = kids(n).iter().map(|r| format!("| {} |", kids(r).iter().map(|c| words(kids(c), Place::Cell)).collect::<Vec<_>>().join(" | "))).collect();
    let sides: Vec<&str> = kids(n).first().map_or(&[][..], kids).iter().map(|c| match c["attrs"]["align"].as_str() {
        Some("left") => ":---",
        Some("center") => ":---:",
        Some("right") => "---:",
        _ => "---",
    }).collect();
    let mut out = rows;
    if kids(n).first().and_then(|r| kids(r).first()).is_some_and(|c| c["type"] == "tableCell") {
        out.insert(0, format!("| {} |", vec![""; sides.len()].join(" | ")));
    }
    if !out.is_empty() {
        out.insert(1, format!("| {} |", sides.join(" | ")));
    }
    out.join("\n")
}

/// Words in the plainest form that reads back the same: as they are, else with the signs that mean something escaped, else with tags for
/// the marks too (`a**"b"**c` is no bold).
fn words(nodes: &[Value], place: Place) -> String {
    if nodes.is_empty() {
        return String::new();
    }
    let want = chars(nodes);
    let mut last = String::new();
    for (escape, tags) in [(false, false), (true, false), (true, true)] {
        last = line(nodes, place, escape, tags);
        if back(&last, place).is_some_and(|b| chars(&b) == want) {
            break;
        }
    }
    last
}

/// What words read as where they stand.
fn back(s: &str, place: Place) -> Option<Vec<Value>> {
    let inside = |t: String, path: &[(&str, usize)]| {
        let mut n = whole(&t, false)?;
        for (kind, at) in path {
            if n["type"] != *kind {
                return None;
            }
            n = n["content"].get(*at)?.clone();
        }
        // nothing stands beside it
        Some(kids(&n).to_vec())
    };
    if s.trim().is_empty() {
        return Some(vec![]);
    }
    match place {
        Place::Paragraph => whole(s, false).filter(|n| n["type"] == "paragraph").map(|n| kids(&n).to_vec()),
        Place::Heading => whole(&format!("# {s}"), false).filter(|n| n["type"] == "heading").map(|n| kids(&n).to_vec()),
        Place::Cell => inside(format!("| {s} |\n| --- |"), &[("table", 0), ("tableRow", 0)]),
        Place::Item => inside(format!("- {}", s.replace('\n', "\n  ")), &[("bulletList", 0), ("listItem", 0)]),
        Place::Task => inside(format!("- [ ] {}", s.replace('\n', "\n  ")), &[("taskList", 0), ("taskItem", 0)]),
        Place::Quote => inside(quoted(s), &[("blockquote", 0)]),
        Place::Title => inside(format!("> [!info] {s}"), &[("callout", 0)]),
    }
}

fn line(nodes: &[Value], place: Place, escape: bool, tags: bool) -> String {
    let sign = |m: &Value, open: bool| -> String {
        let t = m["type"].as_str().unwrap_or("");
        if t == "link" {
            if open {
                return "[".into();
            }
            let h = m["attrs"]["href"].as_str().unwrap_or("");
            let odd = h.is_empty() || h.contains(|c: char| c.is_whitespace() || "()<>\\".contains(c));
            return if odd { format!("](<{}>)", h.replace('\\', "\\\\").replace('<', "\\<").replace('>', "\\>")) } else { format!("]({h})") };
        }
        let (plain, tag) = match t {
            "bold" => ("**", "b"),
            "italic" => ("*", "i"),
            "strike" => ("~~", "s"),
            "highlight" => ("==", "mark"),
            "underline" => ("", "u"),
            _ => return String::new(),
        };
        if tags || plain.is_empty() { format!("<{}{tag}>", if open { "" } else { "/" }) } else { plain.into() }
    };
    let mut out = String::new();
    let mut open: Vec<Value> = vec![];
    // a sign never stands behind a space that it would hold
    let close = |out: &mut String, open: &mut Vec<Value>, to: usize| {
        if open.len() > to {
            let bare = out.trim_end_matches(' ').len();
            let spaces = out.split_off(bare);
            while open.len() > to {
                if let Some(m) = open.pop() {
                    out.push_str(&sign(&m, false));
                }
            }
            out.push_str(&spaces);
        }
    };
    for (at, n) in nodes.iter().enumerate() {
        if n["type"] == "hardBreak" {
            close(&mut out, &mut open, 0);
            out.truncate(out.trim_end_matches(' ').len());
            let last = nodes[at + 1..].iter().all(|n| n["type"] == "hardBreak");
            out.push_str(if last || at == 0 || tags || matches!(place, Place::Heading | Place::Cell | Place::Title) || out.ends_with('\n') { "<br>" } else { "\\\n" });
            continue;
        }
        if n["type"] != "text" {
            close(&mut out, &mut open, 0);
            out.push_str(&write(n));
            continue;
        }
        let t = n["text"].as_str().unwrap_or("");
        let marks: Vec<&Value> = n["marks"].as_array().into_iter().flatten().collect();
        let own = |m: &&&Value| m["type"] == "link" && ((m["attrs"]["href"] == t && address(t) == Some((0, t.len()))) || m["attrs"]["href"].as_str().and_then(|h| h.strip_prefix("mailto:")) == Some(t));
        let address = marks.iter().find(own).is_some();
        let code = marks.iter().any(|m| m["type"] == "code");
        let wanted: Vec<&Value> = marks.iter().filter(|m| m["type"] != "code" && !own(m)).copied().collect();
        // a mark that is open already stays open; the others follow
        let mut stay = 0;
        while stay < open.len() && wanted.contains(&&open[stay]) {
            stay += 1;
        }
        close(&mut out, &mut open, stay);
        let lead = t.len() - t.trim_start_matches(' ').len();
        let more: Vec<Value> = wanted.iter().filter(|m| !open.contains(m)).map(|m| (*m).clone()).collect();
        let t = if more.is_empty() || code { t } else { out.push_str(&t[..lead]); &t[lead..] };
        if t.is_empty() {
            continue;
        }
        // the mark that lasts longest opens first
        let lasts = |m: &Value| nodes[at..].iter().take_while(|n| n["marks"].as_array().is_some_and(|x| x.contains(m))).count();
        let mut more = more;
        more.sort_by_key(|m| std::cmp::Reverse(lasts(m)));
        for m in more {
            out.push_str(&sign(&m, true));
            open.push(m);
        }
        if code {
            let f = "`".repeat(run(t, '`') + 1);
            let pad = if t.starts_with('`') || t.ends_with('`') || (t.starts_with(' ') && t.ends_with(' ') && !t.trim().is_empty()) { " " } else { "" };
            let t = if place == Place::Cell { t.replace('|', "\\|") } else { t.to_string() };
            out.push_str(&format!("{f}{pad}{t}{pad}{f}"));
        } else if address {
            let mail = !t.contains("://");
            out.push_str(&if escape || mail { format!("<{t}>") } else { t.to_string() });
        } else {
            out.push_str(&if escape { escaped(t) } else { t.to_string() });
            if place == Place::Cell && t.contains('|') && !escape {
                let from = out.len() - t.len();
                let cell = out.split_off(from).replace('|', "\\|");
                out.push_str(&cell);
            }
        }
    }
    close(&mut out, &mut open, 0);
    let out = out.trim_matches(' ');
    if !escape {
        return out.to_string();
    }
    out.split('\n').map(begun).collect::<Vec<_>>().join("\n")
}

/// Every sign that means something inside a line, escaped.
fn escaped(t: &str) -> String {
    let mut out = String::with_capacity(t.len() + 8);
    let c: Vec<char> = t.chars().collect();
    for (i, &x) in c.iter().enumerate() {
        if "\\`*_[]<~|&".contains(x) || (x == '=' && (c.get(i + 1) == Some(&'=') || (i > 0 && c[i - 1] == '='))) || (x == '#' && c[i..].iter().all(|x| *x == '#')) {
            out.push('\\');
        }
        out.push(x);
    }
    out
}

/// A line that begins like a list, a heading, a quote or a rule, with that beginning escaped.
fn begun(l: &str) -> String {
    let digits = l.len() - l.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if digits > 0 && l[digits..].starts_with(['.', ')']) {
        return format!("{}\\{}", &l[..digits], &l[digits..]);
    }
    if l.starts_with(['#', '>', '+', '-', '=']) { format!("\\{l}") } else { l.to_string() }
}
