// SPDX-License-Identifier: Apache-2.0
//! Reading GitHub as the person who connected it: repositories, files, issues and pull requests, as plain data for whoever asks. The token
//! is that person's own secret; only this plugin uses it, and only at GitHub. Nothing that is read is kept, and nothing is written there.
//!
//! Alone, a person connects here. Beside a list of connections (`@nuah/connections`) that list decides which connection is used.
#![recursion_limit = "256"]

mod api;

use api::{ask, ask_up_to, commit_name, enc, file_path, moment, repo_path, too_large, unreachable, Answer, MAX_TREE};
use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_kernel::*;
use serde_json::{json, Value};

/// The connection of someone who has only one and gave it no name.
const MAIN: &str = "main";
const PAGE: u64 = 20;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

fn id_of(i: &Value) -> &str {
    i["id"].as_str().unwrap_or(MAIN)
}

fn secret(id: &str) -> String {
    format!("github.token:{id}")
}

fn not_connected() -> Error {
    Error::reason(Category::Denied, "github.not_connected", "GitHub is not connected")
}

fn token_of(cx: &Outbound, id: &str) -> Result<String> {
    cx.secret(&secret(id))?.filter(|t| !t.is_empty()).ok_or_else(not_connected)
}

/// The connection to read with: the one named, or else the person's own.
fn chosen(cx: &Outbound, i: &Value) -> Result<String> {
    Ok(match i["connection"].as_str() {
        Some(id) => id.to_string(),
        // a list that shows no connection means there is none: what is not shown there is not used unasked
        None if cx.provider("connections").is_some() => {
            let found = cx.import("connections", "connections.for", json!({"kind": "github"}))?;
            found["connection"]["id"].as_str().ok_or_else(not_connected)?.to_string()
        }
        None => MAIN.to_string(),
    })
}

fn read(cx: &Outbound, i: &Value, path: &str) -> Result<Answer> {
    let id = chosen(cx, i)?;
    let got = ask(cx, &token_of(cx, &id)?, path)?;
    heard(cx, &id, got)
}

/// What an answer means for the reader and for the list.
fn heard(cx: &Outbound, id: &str, got: Answer) -> Result<Answer> {
    // the list hears that a connection was used, or that its token has ended; it may be absent, and the read does not wait on it
    let tell = |what: &str| {
        if cx.provider("connection_news").is_some() {
            let _ = cx.import("connection_news", what, json!({"id": id}));
        }
    };
    if !got.good() {
        if got.status == 401 {
            tell("connections.check");
        }
        return Err(got.failure());
    }
    tell("connections.touch");
    Ok(got)
}

/// A page of a list at GitHub: its rows, and the number of the next page if there is one.
fn page(cx: &Outbound, i: &Value, path: &str) -> Result<(Value, Value)> {
    let (n, by) = (i["page"].as_u64().unwrap_or(1), i["limit"].as_u64().unwrap_or(PAGE));
    let got = read(cx, i, &format!("{path}{}per_page={by}&page={n}", if path.contains('?') { '&' } else { '?' }))?;
    let next = if got.more() { json!(n + 1) } else { Value::Null };
    Ok((got.read()?, next))
}

fn rows(v: &Value, row: impl Fn(&Value) -> Value) -> Result<Vec<Value>> {
    Ok(v.as_array().ok_or_else(unreachable)?.iter().map(row).collect())
}

/// One line of someone else's words.
fn line(v: &Value) -> String {
    v.as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect()
}

fn at(v: &Value) -> Value {
    json!(v.as_str().and_then(moment))
}

/// What an issue and a pull request have in common.
fn post(x: &Value) -> Value {
    json!({"number": x["number"].as_u64().unwrap_or(0), "title": line(&x["title"]), "state": text(x, "state"), "author": text(&x["user"], "login"), "created": at(&x["created_at"]), "updated": at(&x["updated_at"]), "url": text(x, "html_url")})
}

fn posts(cx: &Outbound, i: &Value, what: &str) -> Result<(Value, Value)> {
    let state = i["state"].as_str().unwrap_or("open");
    page(cx, i, &format!("{}/{what}?state={}", repo_path(text(i, "repo"))?, enc(state)))
}

/// Whose token it is, as a list of connections wants to hear it.
fn account(got: &Answer) -> Option<Value> {
    let name = got.body["login"].as_str().filter(|n| !n.is_empty())?;
    let mut out = json!({"account": name, "status": "active"});
    if let Some(at) = got.expires() {
        out["expires"] = json!(at);
    }
    Some(out)
}

pub struct Github;

impl Plugin for Github {
    fn manifest(&self) -> Manifest {
        let s = |max: u32| json!({"type": "string", "maxLength": max});
        let secret = json!({"type": "string", "maxLength": 500, "x-secret": true});
        let string = json!({"type": "string"});
        let whole = json!({"type": "integer", "minimum": 0, "maximum": 9_007_199_254_740_991u64});
        let time = json!({"type": ["integer", "null"], "minimum": -9_007_199_254_740_991i64, "maximum": 9_007_199_254_740_991u64});
        let next = json!({"type": ["integer", "null"], "minimum": 0, "maximum": 9_007_199_254_740_991u64, "description": "Pass it on to read further; null at the end"});
        let object = |required: Value, properties: Value| json!({"type": "object", "required": required, "properties": properties, "additionalProperties": false});
        let list = |of: &Value| json!({"type": "array", "items": of});
        let id = json!({"type": "string", "minLength": 1, "maxLength": 100, "description": "Which of the person's own connections; their only one when left out"});
        let state = json!({"type": "string", "enum": ["open", "closed", "all"], "default": "open"});
        let input = |required: Value, more: Value| {
            let mut p = json!({"connection": id, "page": {"type": "integer", "minimum": 1, "maximum": 1000}, "limit": {"type": "integer", "minimum": 1, "maximum": 50}});
            p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            object(required, p)
        };
        let is_account = object(json!(["account", "status"]), json!({"account": string, "status": {"type": "string", "enum": ["active"]}, "expires": whole}));
        let is_checked = object(json!(["status"]), json!({"account": string, "status": {"type": "string", "enum": ["active", "needs_key"]}, "expires": whole, "message": string}));
        let post = |more: Value| {
            let mut p = json!({"number": whole, "title": string, "state": string, "author": string, "created": time, "updated": time, "url": string});
            p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            object(json!(["number", "title", "state", "author", "created", "updated", "url"]), p)
        };
        let whys = json!({
            "github.not_connected": "GitHub is not connected", "github.needs_key": "GitHub no longer accepts that token: connect GitHub again", "github.no_access": "That token may not read this at GitHub",
            "github.missing": "GitHub has nothing there that this token may see", "github.busy": "GitHub asks to wait before asking again; `wait_seconds` says how long", "github.unreachable": "GitHub could not be reached, or did not answer in time",
            "github.too_large": "That is too large to read here", "github.not_text": "That is not a file of text", "github.refused": "That names nothing at GitHub, or GitHub refused the request"});
        // a read has nothing to take back; the declaration has no word for that but this one
        let reads = |description: &str, input: Value, output: Value| {
            json!({"kind": "outbound", "permission": "github.use", "description": description, "input": input, "output": output, "reasons": whys,
                "effects": {"changes": "Nothing", "external": "Reads at GitHub as you", "recovery": "irreversible", "retry": "safe", "cancel": "finishes"}})
        };
        let by_id = object(json!([]), json!({"id": id}));
        serde_json::from_value(json!({
            "manifest": 2, "id": "@nuah/github", "version": "0.2.0", "name": "GitHub", "publisher": "nuah", "namespaces": ["github"],
            "description": "Read your repositories, files, issues and pull requests at GitHub, with a token of your own",
            "requires": {"capabilities": ["net", "secrets"]},
            "imports": {
                "connections": {"plugin": "@nuah/connections", "version": ">=0.1, <1", "operations": ["connections.for"], "optional": true},
                "connection_news": {"plugin": "@nuah/connections", "version": ">=0.1, <1", "operations": ["connections.check", "connections.touch"], "optional": true}},
            "provides": [{"extension_point": "connections.kind", "optional": true, "operations": ["github.connect", "github.check", "github.disconnect"], "data": {
                "id": "github", "icon": "github", "order": 10, "abilities": ["repositories", "issues"],
                "title": {"en": "GitHub", "ar": "غيت هاب"},
                "description": {"en": "Your repositories, issues and pull requests, only to read", "ar": "مستودعاتك ومشكلاتك وطلبات الدمج، للقراءة فقط"},
                "fields": [{"key": "token", "kind": "secret", "required": true, "title": {"en": "Fine-grained token", "ar": "رمز وصول دقيق"},
                    "hint": {"en": "Create one at GitHub that may read only what you want read here.", "ar": "أنشئه في غيت هاب بصلاحية قراءة ما تريد قراءته هنا فقط."}}],
                "docs": {"url": "https://github.com/settings/personal-access-tokens/new", "text": {"en": "Create a token", "ar": "أنشئ رمزًا"}},
                "connect_op": "github.connect", "check_op": "github.check", "disconnect_op": "github.disconnect"}}],
            "permissions": {"github.use": {"description": "Connect GitHub with a token of your own and read through it", "default": ["admin", "member"]}},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "wait_seconds": {"type": "integer", "minimum": 1, "maximum": 60, "default": 20, "title": "Seconds to wait for GitHub", "x-tier": "operator", "x-apply": "live"}}},
            "operations": {
                "github.connect": {"kind": "outbound", "permission": "github.use", "description": "Try a token at GitHub and, if it works, keep it as your secret. Says whose it is and when it ends",
                    "input": object(json!(["fields"]), json!({"id": id, "fields": object(json!(["token"]), json!({"token": secret}))})), "output": is_account,
                    "reasons": {"github.bad_token": "GitHub did not accept that token", "github.busy": whys["github.busy"], "github.unreachable": whys["github.unreachable"], "github.refused": whys["github.refused"]},
                    "effects": {"changes": "Keeps the token as your secret, in place of an earlier one", "external": "Asks GitHub whose token it is", "recovery": "reversible", "undo": "github.disconnect", "retry": "safe", "cancel": "finishes"}},
                "github.check": {"kind": "outbound", "permission": "github.use", "description": "Ask GitHub whether a connection still works", "input": by_id, "output": is_checked, "reasons": whys,
                    "effects": {"changes": "Nothing", "external": "Asks GitHub whose token it is", "recovery": "irreversible", "retry": "safe", "cancel": "finishes"}},
                "github.disconnect": {"kind": "command", "permission": "github.use", "description": "Forget the token of a connection. It still works at GitHub until it is deleted there", "input": by_id,
                    "output": object(json!(["forgotten"]), json!({"forgotten": {"type": "boolean"}})),
                    "effects": {"changes": "Deletes your token here", "recovery": "irreversible"}},
                "github.keep": {"kind": "command", "permission": "github.use", "description": "Keep a token of your own without trying it (github.connect calls this once it has)",
                    "input": object(json!(["id", "token"]), json!({"id": id, "token": secret})), "output": object(json!([]), json!({})),
                    "effects": {"changes": "Keeps the token as your secret, in place of an earlier one", "recovery": "reversible", "undo": "github.disconnect"}},
                "github.repos": reads("The repositories you can reach, the last changed first", input(json!([]), json!({})),
                    object(json!(["repos", "next"]), json!({"next": next, "repos": list(&object(json!(["repo", "description", "private", "branch", "updated", "url"]), json!({"repo": string, "description": string, "private": {"type": "boolean"}, "branch": string, "updated": time, "url": string})))}))),
                "github.search": reads("Search repositories, or the code in them, in GitHub's own way of asking", input(json!(["query"]), json!({"query": {"type": "string", "minLength": 1, "maxLength": 300}, "in": {"type": "string", "enum": ["repositories", "code"], "default": "repositories"}})),
                    object(json!(["found", "total", "incomplete", "next"]), json!({"next": next, "total": whole, "incomplete": {"type": "boolean", "description": "GitHub stopped looking before it was done"},
                        "found": list(&object(json!(["repo", "description", "url"]), json!({"repo": string, "path": string, "description": string, "url": string})))}))),
                "github.file": reads("The words of a file, or the names in a folder. A long file comes in pieces: pass `next` as `from`, and compare `sha` to see that it is still the same file",
                    object(json!(["repo"]), json!({"connection": id, "repo": s(140), "path": s(500), "ref": {"type": "string", "minLength": 1, "maxLength": 200, "description": "A branch, tag or commit; the main branch when left out"},
                        "from": {"type": "integer", "minimum": 0, "maximum": 100_000_000, "description": "The character to begin at"}, "limit": {"type": "integer", "minimum": 1, "maximum": 100_000, "default": 20_000}})),
                    object(json!(["kind", "next"]), json!({"kind": {"type": "string", "enum": ["file", "folder"]}, "next": next, "text": string, "size": whole, "sha": string, "url": string,
                        "entries": list(&object(json!(["name", "path", "kind", "size"]), json!({"name": string, "path": string, "kind": string, "size": whole})))}))),
                "github.repo": reads("What a repository is, and the latest commit of its main branch",
                    object(json!(["repo"]), json!({"connection": id, "repo": s(140)})),
                    object(json!(["repo", "description", "private", "stars", "license", "branch", "commit", "url"]), json!({"repo": string, "description": string, "private": {"type": "boolean"}, "stars": whole,
                        "license": {"type": ["string", "null"], "description": "The licence GitHub found, by its SPDX name; NOASSERTION when it could not name it"},
                        "branch": string, "commit": {"type": ["string", "null"], "description": "Null while the repository has no commit"}, "url": string}))),
                "github.tree": reads("The files of a repository at one commit, all folders together. `cut` means GitHub left some out: a file that is not listed may still be there",
                    object(json!(["repo", "commit"]), json!({"connection": id, "repo": s(140), "commit": {"type": "string", "maxLength": 64, "description": "The whole name of the commit, as github.repo gives it"}})),
                    object(json!(["commit", "files", "cut"]), json!({"commit": string, "cut": {"type": "boolean"}, "files": list(&object(json!(["path", "size", "sha"]), json!({"path": string, "size": whole, "sha": string})))}))),
                "github.issues": reads("The issues of a repository, the newest first. GitHub counts pull requests among them, so a page may hold fewer than `limit`", input(json!(["repo"]), json!({"repo": s(140), "state": state})),
                    object(json!(["issues", "next"]), json!({"next": next, "issues": list(&post(json!({"labels": list(&string), "comments": whole})))}))),
                "github.pulls": reads("The pull requests of a repository, the newest first", input(json!(["repo"]), json!({"repo": s(140), "state": state})),
                    object(json!(["pulls", "next"]), json!({"next": next, "pulls": list(&post(json!({"draft": {"type": "boolean"}})))})))
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.provide("connections.kind", |_, _| Ok(json!({})));
        b.op("github.keep", |tx, i| {
            tx.set_secret(&secret(id_of(&i)), text(&i, "token"))?;
            Ok(json!({}))
        });
        b.op("github.disconnect", |tx, i| Ok(json!({"forgotten": tx.delete_secret(&secret(id_of(&i)))?})));
        b.outbound("github.connect", |cx, i| {
            let bad = || Error::reason(Category::Invalid, "github.bad_token", "GitHub did not accept that token");
            let token = text(&i["fields"], "token");
            if token.is_empty() || !token.chars().all(|c| c.is_ascii_graphic()) {
                return Err(bad());
            }
            let got = ask(cx, token, "/user")?;
            if !got.good() {
                return Err(if got.busy().is_none() && [401, 403].contains(&got.status) { bad() } else { got.failure() });
            }
            let is = account(&got).ok_or_else(unreachable)?;
            cx.call("github.keep", json!({"id": id_of(&i), "token": token}))?;
            Ok(is)
        });
        b.outbound("github.check", |cx, i| {
            let got = ask(cx, &token_of(cx, id_of(&i))?, "/user")?;
            if got.status == 401 {
                return Ok(json!({"status": "needs_key", "message": "GitHub no longer accepts that token"}));
            }
            if !got.good() {
                return Err(got.failure());
            }
            account(&got).ok_or_else(unreachable)
        });
        b.outbound("github.repos", |cx, i| {
            let (got, next) = page(cx, &i, "/user/repos?sort=updated")?;
            let repos = rows(&got, |r| json!({"repo": text(r, "full_name"), "description": line(&r["description"]), "private": r["private"] == true, "branch": text(r, "default_branch"), "updated": at(&r["updated_at"]), "url": text(r, "html_url")}))?;
            Ok(json!({"repos": repos, "next": next}))
        });
        b.outbound("github.search", |cx, i| {
            let code = i["in"] == "code";
            let (got, next) = page(cx, &i, &format!("/search/{}?q={}", if code { "code" } else { "repositories" }, enc(text(&i, "query"))))?;
            let found = rows(&got["items"], |x| {
                let repo = if code { &x["repository"] } else { x };
                let mut row = json!({"repo": text(repo, "full_name"), "description": line(&repo["description"]), "url": text(x, "html_url")});
                if code {
                    row["path"] = json!(text(x, "path"));
                }
                row
            })?;
            Ok(json!({"found": found, "total": got["total_count"].as_u64().unwrap_or(0), "incomplete": got["incomplete_results"] == true, "next": next}))
        });
        b.outbound("github.file", |cx, i| {
            let mut path = format!("{}/contents/{}", repo_path(text(&i, "repo"))?, file_path(text(&i, "path"))?);
            if let Some(r) = i["ref"].as_str() {
                path.push_str(&format!("?ref={}", enc(r)));
            }
            let got = read(cx, &i, &path)?.read()?;
            if got.is_array() {
                let kind = |x: &Value| if x["type"] == "dir" { "folder".to_string() } else { text(x, "type").to_string() };
                let entries = rows(&got, |x| json!({"name": text(x, "name"), "path": text(x, "path"), "kind": kind(x), "size": x["size"].as_u64().unwrap_or(0)}))?;
                return Ok(json!({"kind": "folder", "entries": entries, "next": null}));
            }
            let not_text = || Error::reason(Category::Invalid, "github.not_text", "That is not a file of text");
            if got["type"] != "file" {
                return Err(not_text());
            }
            // beyond a megabyte GitHub answers without the words
            if got["encoding"] != "base64" {
                return Err(too_large());
            }
            let packed: String = text(&got, "content").split_whitespace().collect();
            let bytes = STANDARD.decode(packed).map_err(|_| unreachable())?;
            if bytes.contains(&0) {
                return Err(not_text());
            }
            let (from, limit) = (i["from"].as_u64().unwrap_or(0) as usize, i["limit"].as_u64().unwrap_or(20_000) as usize);
            let words = String::from_utf8_lossy(&bytes);
            let mut rest = words.chars().skip(from);
            let piece: String = rest.by_ref().take(limit).collect();
            let next = rest.next().map(|_| from + limit);
            Ok(json!({"kind": "file", "text": piece, "next": next, "size": bytes.len(), "sha": text(&got, "sha"), "url": text(&got, "html_url")}))
        });
        b.outbound("github.repo", |cx, i| {
            let path = repo_path(text(&i, "repo"))?;
            let id = chosen(cx, &i)?;
            let token = token_of(cx, &id)?;
            let about = heard(cx, &id, ask(cx, &token, &path)?)?.read()?;
            let head = ask(cx, &token, &format!("{path}/commits/HEAD"))?;
            // 409 is how GitHub says that there is no commit yet
            let commit = match head.status {
                409 => Value::Null,
                _ => json!(commit_name(text(&heard(cx, &id, head)?.read()?, "sha")).map_err(|_| unreachable())?),
            };
            let name = Some(text(&about, "full_name")).filter(|n| repo_path(n).is_ok()).unwrap_or(text(&i, "repo"));
            Ok(json!({"repo": name, "description": line(&about["description"]), "private": about["private"] == true, "stars": about["stargazers_count"].as_u64().unwrap_or(0),
                "license": about["license"]["spdx_id"].as_str(), "branch": text(&about, "default_branch"), "commit": commit, "url": text(&about, "html_url")}))
        });
        b.outbound("github.tree", |cx, i| {
            let path = repo_path(text(&i, "repo"))?;
            let commit = commit_name(text(&i, "commit"))?;
            let id = chosen(cx, &i)?;
            let got = ask_up_to(cx, &token_of(cx, &id)?, &format!("{path}/git/trees/{commit}?recursive=1"), MAX_TREE)?;
            let got = heard(cx, &id, got)?.read()?;
            // folders, links (mode 120000) and other repositories are not files
            let files: Vec<Value> = got["tree"].as_array().ok_or_else(unreachable)?.iter()
                .filter(|f| f["type"] == "blob" && text(f, "mode").starts_with("100"))
                .map(|f| json!({"path": text(f, "path"), "size": f["size"].as_u64().unwrap_or(0), "sha": text(f, "sha")}))
                .collect();
            Ok(json!({"commit": commit, "files": files, "cut": got["truncated"] != false}))
        });
        b.outbound("github.issues", |cx, i| {
            let (got, next) = posts(cx, &i, "issues")?;
            let mut issues = vec![];
            for x in got.as_array().ok_or_else(unreachable)?.iter().filter(|x| x["pull_request"].is_null()) {
                let mut row = post(x);
                row["labels"] = x["labels"].as_array().into_iter().flatten().map(|l| line(&l["name"])).collect();
                row["comments"] = json!(x["comments"].as_u64().unwrap_or(0));
                issues.push(row);
            }
            Ok(json!({"issues": issues, "next": next}))
        });
        b.outbound("github.pulls", |cx, i| {
            let (got, next) = posts(cx, &i, "pulls")?;
            let pulls = rows(&got, |x| {
                let mut row = post(x);
                row["draft"] = json!(x["draft"] == true);
                if x["merged_at"].is_string() {
                    row["state"] = json!("merged");
                }
                row
            })?;
            Ok(json!({"pulls": pulls, "next": next}))
        });
    }
}
