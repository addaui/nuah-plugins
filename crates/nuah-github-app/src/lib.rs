// SPDX-License-Identifier: Apache-2.0
//! A GitHub App of this installation's own, and what it is for: a person signs in with a button, and a plugin the operator named gets a
//! pass for one repository of theirs, for as long as one send. The person's own right is asked at GitHub every time. The app's private key
//! belongs to the installation and is opened only by this plugin itself, after that was checked.
#![recursion_limit = "256"]

mod hub;

use hub::{ask, basic, enc, missing, repo_path, sha256, signs, unreachable, word, API, SITE};
use nuah_kernel::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

const ID: &str = "@nuah/github-app";
const APP: &str = "githubapp.app";
const PEOPLE: &str = "githubapp.people";
const STATES: &str = "githubapp.states";
const PERMITS: &str = "githubapp.permits";
const MANAGE: &str = "githubapp.manage";
/// How long a person has on GitHub's pages.
const STATE: i64 = 10 * 60_000;
/// How long the plugin that sends has to use a permit.
const PERMIT: i64 = 60_000;
/// GitHub ends a pass after an hour.
const HOUR: i64 = 3_600_000;
/// A sign-in is renewed this long before it ends.
const EARLY: i64 = 5 * 60_000;
const FORM: &str = "application/x-www-form-urlencoded";
const JSON: &str = "application/json";

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

fn why(category: Category, code: &str, words: &str) -> Error {
    Error::reason(category, code, words)
}
fn not_set_up() -> Error {
    why(Category::NotFound, "githubapp.not_set_up", "GitHub is not set up here yet")
}
fn not_signed_in() -> Error {
    why(Category::Denied, "githubapp.not_signed_in", "You have not signed in to GitHub here")
}
fn again() -> Error {
    why(Category::Denied, "githubapp.sign_in_again", "Your sign-in to GitHub has ended: sign in again")
}
fn old_link() -> Error {
    why(Category::Invalid, "githubapp.old_link", "That way back from GitHub is used up, too old or not yours. Start again")
}
fn no_permit() -> Error {
    why(Category::Denied, "githubapp.no_permit", "Only a plugin the operator named gets a pass")
}
fn not_installed() -> Error {
    why(Category::Denied, "githubapp.not_installed", "The app may not reach that repository: choose it at GitHub")
}

fn app(tx: &Tx) -> Result<Option<Value>> {
    Ok(tx.get(APP, "app")?.map(|d| d.body))
}

/// The name of a person's own record.
fn me(tx: &Tx) -> String {
    tx.who().subject.clone()
}

/// Where GitHub sends the person back to: a page of this installation, over https, or on this computer.
fn safe_address(a: &str) -> bool {
    let plain = |s: &str| s.bytes().all(|b| b.is_ascii_graphic()) && !s.contains(['?', '#', '@', '\\', '"', '<', '>']);
    let local = |s: &str| ["localhost", "127.0.0.1"].iter().any(|h| s.strip_prefix(h).is_some_and(|r| r.starts_with(['/', ':'])));
    let https = a.strip_prefix("https://").is_some_and(|r| !r.starts_with(['/', ':']) && r.contains('/'));
    plain(a) && (https || a.strip_prefix("http://").is_some_and(local))
}

/// Write down that this person went to GitHub, and what for. Only a print of the word is kept.
fn begin(tx: &mut Tx, what: &str, more: Value) -> Result<String> {
    let now = tx.now();
    for d in tx.query(STATES, &Query::new().limit(100))?.items {
        if d.body["until"].as_i64().unwrap_or(0) < now {
            tx.delete(STATES, &d.id)?;
        }
    }
    let state = format!("{}{}", tx.new_id(), tx.new_id());
    let mut body = more;
    body["what"] = json!(what);
    body["until"] = json!(now + STATE);
    tx.put(STATES, &sha256(&state), body, Expect::Absent)?;
    Ok(state)
}

/// The person's key, renewed when it is about to end. Asked twice at once it is renewed once: GitHub takes a renewing key one time.
fn key(cx: &Outbound) -> Result<String> {
    let read = || -> Result<Value> {
        let s = cx.secret("sign-in")?.ok_or_else(not_signed_in)?;
        serde_json::from_str(&s).map_err(|_| not_signed_in())
    };
    let good = |s: &Value| s["until"].as_i64().is_none_or(|u| u - EARLY > cx.now());
    // a sign-in to an app that is gone opens nothing
    let about = cx.call("githubapp.about", json!({}))?;
    if about["ready"] != true {
        return Err(not_set_up());
    }
    if about["signed_in"] != true {
        return Err(if about["again"] == true { again() } else { not_signed_in() });
    }
    let s = read()?;
    if good(&s) {
        return Ok(text(&s, "key").to_string());
    }
    static LINES: OnceLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = OnceLock::new();
    let line = LINES.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner()).entry(cx.who().subject.clone()).or_default().clone();
    let _one = line.lock().unwrap_or_else(|e| e.into_inner());
    let s = read()?;
    if good(&s) {
        return Ok(text(&s, "key").to_string());
    }
    match cx.call_as_self("githubapp.app.exchange", json!({"renew": s["renew"]})) {
        Ok(new) => {
            cx.call("githubapp.keep", json!({"account": about["account"], "key": new["key"], "until": new["until"], "renew": new["renew"]}))?;
            Ok(text(&new, "key").to_string())
        }
        Err(e) if e.reason.as_deref() == Some("githubapp.not_accepted") => {
            cx.call("githubapp.ended", json!({}))?;
            Err(again())
        }
        Err(e) => Err(e),
    }
}

/// Read at GitHub as the person.
fn as_person(cx: &Outbound, key: &str, url: &str) -> Result<Value> {
    let got = ask(cx, "GET", url, &format!("Bearer {key}"), None)?;
    match got.status {
        200 => Ok(got.body),
        401 => {
            cx.call("githubapp.ended", json!({}))?;
            Err(again())
        }
        _ => Err(missing()),
    }
}

/// All rows of a list, up to `most` pages of a hundred, and whether there were more.
fn all(cx: &Outbound, key: &str, path: &str, rows: &str, most: usize) -> Result<(Vec<Value>, bool)> {
    let mut found = vec![];
    for n in 1..=most {
        let got = as_person(cx, key, &format!("{API}{path}?per_page=100&page={n}"))?;
        let page = got[rows].as_array().ok_or_else(unreachable)?;
        found.extend(page.iter().cloned());
        if page.len() < 100 {
            return Ok((found, false));
        }
    }
    Ok((found, true))
}

/// Keys GitHub gave a person, as this plugin keeps them.
fn given(got: &Value, now: i64) -> Result<Value> {
    let key = Some(text(got, "access_token")).filter(|k| !k.is_empty()).ok_or_else(|| why(Category::Denied, "githubapp.not_accepted", "GitHub did not accept that"))?;
    Ok(json!({"key": key, "until": got["expires_in"].as_i64().map(|s| now + s * 1000), "renew": got["refresh_token"].as_str()}))
}

/// The app's own keys, which only work done as this plugin itself can open.
fn own(cx: &Outbound) -> Result<Own> {
    let s: Value = cx.secret("app")?.and_then(|s| serde_json::from_str(&s).ok()).ok_or_else(not_set_up)?;
    let word = |k: &str| text(&s, k).to_string();
    Ok(Own { client: word("client"), secret: word("secret"), pem: word("pem"), back: word("back") })
}
struct Own {
    client: String,
    secret: String,
    pem: String,
    back: String,
}

fn finish(cx: &Outbound, i: &Value) -> Result<Value> {
    let code = text(i, "code");
    let s = cx.call("githubapp.state.take", json!({"state": i["state"]}))?;
    if text(&s, "what").is_empty() {
        return Err(old_link());
    }
    let not_accepted = || why(Category::Denied, "githubapp.not_accepted", "GitHub did not accept that");
    if s["what"] == "setup" {
        let got = ask(cx, "POST", &format!("{API}/app-manifests/{}/conversions", enc(code)), "", None)?;
        let b = &got.body;
        if !got.good() || !signs(text(b, "pem")) || ["client_id", "client_secret", "slug"].iter().any(|k| text(b, k).is_empty()) {
            return Err(not_accepted());
        }
        cx.call_as_self("githubapp.app.keep", json!({"client": b["client_id"], "slug": b["slug"], "name": b["name"], "owner": b["owner"]["login"], "for_others": s["for_others"], "back": s["back"], "secret": b["client_secret"], "pem": b["pem"]}))?;
        return Ok(json!({"what": "setup"}));
    }
    let verifier = cx.secret("verifier")?.unwrap_or_default();
    let new = cx.call_as_self("githubapp.app.exchange", json!({"code": code, "verifier": verifier}))?;
    let me = ask(cx, "GET", &format!("{API}/user"), &format!("Bearer {}", text(&new, "key")), None)?;
    let account = Some(text(&me.body, "login")).filter(|a| me.good() && !a.is_empty()).ok_or_else(not_accepted)?;
    cx.call("githubapp.keep", json!({"account": account, "key": new["key"], "until": new["until"], "renew": new["renew"]}))?;
    Ok(json!({"what": "sign_in", "account": account}))
}

/// A key for one repository, after GitHub said that this person has that right there and sees the installation that reaches it.
fn pass(cx: &Outbound, i: &Value) -> Result<Value> {
    let p = cx.call("githubapp.permit.take", json!({"permit": i["permit"]}))?;
    let path = repo_path(text(&p, "repo"))?;
    let key = key(cx)?;
    let about = as_person(cx, &key, &path)?;
    let id = about["id"].as_u64().ok_or_else(unreachable)?;
    let send = p["need"] == "send";
    if about["permissions"][if send { "push" } else { "pull" }] != true {
        return Err(why(Category::Denied, "githubapp.no_right", "You may not do that in this repository"));
    }
    let (seen, _) = all(cx, &key, "/user/installations", "installations", 3)?;
    let seen: Vec<u64> = seen.iter().filter_map(|x| x["id"].as_u64()).collect();
    let made = cx.call_as_self("githubapp.app.pass", json!({"repo": p["repo"], "id": id, "seen": seen, "send": send, "workflows": p["workflows"] == true}))?;
    Ok(json!({"key": made["key"], "ends": cx.now() + HOUR, "repo": p["repo"]}))
}

pub struct GithubApp;

impl Plugin for GithubApp {
    fn manifest(&self) -> Manifest {
        let string = json!({"type": "string"});
        let s = |max: u32| json!({"type": "string", "minLength": 1, "maxLength": max});
        let hidden = |max: u32| json!({"type": "string", "maxLength": max, "x-secret": true});
        let maybe_hidden = json!({"type": ["string", "null"], "maxLength": 4000, "x-secret": true});
        let time = json!({"type": ["integer", "null"], "minimum": 0, "maximum": 9_007_199_254_740_991u64});
        let whole = json!({"type": "integer", "minimum": 0, "maximum": 9_007_199_254_740_991u64});
        let flag = json!({"type": "boolean"});
        let object = |required: &[&str], properties: Value| json!({"type": "object", "required": required, "properties": properties, "additionalProperties": false});
        let nothing = object(&[], json!({}));
        let reasons = json!({
            "githubapp.not_set_up": "GitHub is not set up here yet: an administrator does it once", "githubapp.not_signed_in": "You have not signed in to GitHub here", "githubapp.sign_in_again": "Your sign-in to GitHub has ended: sign in again",
            "githubapp.not_installed": "The app may not reach that repository: choose it at GitHub", "githubapp.no_right": "You may not do that in this repository", "githubapp.missing": "GitHub has nothing there that you may see",
            "githubapp.busy": "GitHub asks to wait before asking again", "githubapp.unreachable": "GitHub could not be reached, or did not answer in time", "githubapp.not_accepted": "GitHub did not accept that",
            "githubapp.old_link": "That way back from GitHub is used up, too old or not yours", "githubapp.no_permit": "Only a plugin the operator named gets a pass", "githubapp.bad_address": "The way back must be an https address without a question mark, or one on this computer",
            "githubapp.set_up_already": "GitHub is set up here already: remove that first"});
        let op = |kind: &str, permission: &str, words: &str, input: &Value, output: &Value, changes: &str, external: &str| {
            let mut o = json!({"kind": kind, "permission": permission, "description": words, "input": input, "output": output, "reasons": reasons});
            if kind != "query" {
                o["effects"] = json!({"changes": changes, "recovery": "irreversible"});
            }
            if kind == "outbound" {
                o["effects"]["external"] = json!(external);
                o["effects"]["retry"] = json!("safe");
                o["effects"]["cancel"] = json!("finishes");
            }
            o
        };
        let keys = object(&["account", "key", "until", "renew"], json!({"account": s(200), "key": hidden(4000), "until": time, "renew": maybe_hidden}));
        let need = json!({"type": "string", "enum": ["send", "get"]});
        let me = "githubapp.self";
        serde_json::from_value(json!({
            "manifest": 2, "id": ID, "version": "0.1.0", "name": "GitHub sign-in", "publisher": "nuah", "namespaces": ["githubapp"],
            "description": "Sign in to GitHub with a button, and give a plugin the operator named a pass for one repository, for as long as one send",
            "requires": {"capabilities": ["net", "secrets"], "ports": ["secrets", "net"]},
            "permissions": {
                "githubapp.manage": {"description": "Set the sign-in with GitHub up for everybody here, and remove it", "default": ["admin"]},
                "githubapp.use": {"description": "Sign in to GitHub and use your repositories there", "default": ["admin", "member"]},
                "githubapp.give": {"description": "Ask for a pass to a repository for the person the work is for (give it only to the plugin that sends)", "default": []},
                "githubapp.self": {"description": "Open the keys of the app (only this plugin itself, after it has checked who asks)", "default": [format!("plugin:{ID}")]}},
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "wait_seconds": {"type": "integer", "minimum": 1, "maximum": 60, "default": 20, "title": "Seconds to wait for GitHub", "x-tier": "operator", "x-apply": "live"}}},
            "data": {"schema": {"version": 1, "collections": {
                "githubapp.app": {"type": "object", "required": ["client", "slug", "name", "back"], "properties": {"client": string, "slug": string, "name": string, "owner": string, "for_others": flag, "back": string}},
                "githubapp.people": {"type": "object", "per_subject": true, "required": ["account", "client"], "properties": {"account": string, "client": string, "ended": flag}},
                "githubapp.states": {"type": "object", "per_subject": true, "required": ["what", "until"], "properties": {"what": string, "until": {"type": "integer"}, "back": string, "for_others": flag}},
                "githubapp.permits": {"type": "object", "required": ["for", "until", "repo", "need"], "properties": {"for": string, "until": {"type": "integer"}, "repo": string, "need": string, "workflows": flag}}}}},
            "operations": {
                "githubapp.about": op("query", "githubapp.use", "Whether GitHub is set up here, and whether you are signed in to it. `again` means that your sign-in has ended", &nothing,
                    &object(&["ready", "may_set_up", "signed_in"], json!({"ready": flag, "may_set_up": flag, "signed_in": flag, "again": flag, "account": string, "name": string, "owner": string, "for_others": flag, "install_url": string, "manage_url": string})), "", ""),
                "githubapp.setup": op("command", MANAGE, "Begin to make the app of this installation: post `manifest` to `url` from the person's own browser. GitHub sends them back to `back` with a code for `githubapp.finish`. `for_others` lets other accounts and organisations use it too",
                    &object(&["back", "for_others", "name"], json!({"back": s(500), "for_others": flag, "name": s(34)})), &object(&["url", "manifest", "state"], json!({"url": string, "manifest": string, "state": string})), "Remembers for ten minutes that you went to GitHub", ""),
                "githubapp.sign_in": op("command", "githubapp.use", "Begin to sign in: open `url` in the person's own browser. GitHub sends them back with a code for `githubapp.finish`", &nothing, &object(&["url"], json!({"url": string})), "Remembers for ten minutes that you went to GitHub", ""),
                "githubapp.finish": op("outbound", "githubapp.use", "Take what GitHub sent the person back with, once and within ten minutes: the end of a setup or of a sign-in", &object(&["code", "state"], json!({"code": hidden(500), "state": s(200)})),
                    &object(&["what"], json!({"what": {"type": "string", "enum": ["setup", "sign_in"]}, "account": string})), "Keeps the app's keys, or your sign-in, sealed", "Exchanges the code at GitHub"),
                "githubapp.sign_out": op("outbound", "githubapp.use", "End your sign-in here and at GitHub. `ended_there` is false when GitHub could not be told", &nothing, &object(&["ended_there"], json!({"ended_there": flag})), "Forgets your keys to GitHub", "Ends the app's right to act as you"),
                "githubapp.forget": op("outbound", MANAGE, "Remove the app from here. Everybody is signed out. The app itself stays at GitHub until it is deleted there", &nothing, &nothing, "Forgets the app and its keys", "Nothing is asked"),
                "githubapp.repos": op("outbound", "githubapp.use", "The repositories you let the app reach, and whether you may send to each. `installed` is false when you have chosen none yet; `cut`, that there are more", &nothing,
                    &object(&["repos", "cut", "installed"], json!({"cut": flag, "installed": flag, "repos": {"type": "array", "items": object(&["repo", "private", "branch", "updated", "send"], json!({"repo": string, "private": flag, "branch": string, "updated": string, "send": flag}))}})), "Nothing", "Reads at GitHub as you"),
                "githubapp.holds": op("outbound", "githubapp.use", "Whether a branch at GitHub has a commit in it, for a send whose end was not heard", &object(&["repo", "branch", "commit"], json!({"repo": s(200), "branch": s(250), "commit": s(64)})),
                    &object(&["holds"], json!({"holds": flag})), "Nothing", "Reads at GitHub as you"),
                "githubapp.permit": op("command", "githubapp.give", "Let the person you work for open one pass, once and within a minute, with `githubapp.pass`. `workflows` lets it change GitHub's own workflow files too", &object(&["repo", "need"], json!({"repo": s(200), "need": need, "workflows": flag})),
                    &object(&["permit"], json!({"permit": string})), "Remembers the permit for a minute", ""),
                "githubapp.pass": op("outbound", "githubapp.use", "A key for one repository, valid for an hour at most, with a permit of the plugin that sends. The person's right is asked at GitHub first", &object(&["permit"], json!({"permit": s(200)})),
                    &object(&["key", "ends", "repo"], json!({"key": hidden(4000), "ends": whole, "repo": string})), "Uses the permit up", "Asks GitHub for the key"),
                "githubapp.pass.end": op("outbound", "githubapp.use", "End a pass before its time", &object(&["key"], json!({"key": hidden(4000)})), &object(&["ended"], json!({"ended": flag})), "Nothing", "Ends the key at GitHub"),
                "githubapp.state.take": op("command", "githubapp.use", "Use a way back from GitHub up (githubapp.finish does this)", &object(&["state"], json!({"state": s(200)})), &object(&["what"], json!({"what": string, "back": string, "for_others": flag})), "Forgets it", ""),
                "githubapp.permit.take": op("command", "githubapp.use", "Use a permit up (githubapp.pass does this)", &object(&["permit"], json!({"permit": s(200)})), &object(&["repo", "need", "workflows"], json!({"repo": string, "need": string, "workflows": flag})), "Forgets it", ""),
                "githubapp.keep": op("command", "githubapp.use", "Keep your own sign-in (githubapp.finish does this once GitHub said whose it is)", &keys, &nothing, "Keeps the keys as your secret, in place of earlier ones", ""),
                "githubapp.ended": op("command", "githubapp.use", "Note that GitHub no longer takes your sign-in", &nothing, &nothing, "Forgets your keys to GitHub", ""),
                "githubapp.drop": op("command", "githubapp.use", "Forget your sign-in here (githubapp.sign_out does this)", &nothing, &nothing, "Forgets your keys to GitHub", ""),
                "githubapp.app.keep": op("command", me, "Write the app down", &object(&["client", "slug", "name", "for_others", "back", "secret", "pem"], json!({"client": s(200), "slug": s(200), "name": s(200), "owner": {"type": ["string", "null"]}, "for_others": flag, "back": s(500), "secret": hidden(500), "pem": hidden(20_000)})), &nothing, "Keeps the app's keys, sealed", ""),
                "githubapp.app.drop": op("command", me, "Forget the app and its keys", &nothing, &nothing, "Forgets the app and its keys", ""),
                "githubapp.app.exchange": op("outbound", me, "Exchange a code, or a renewing key, for a person's keys", &object(&[], json!({"code": hidden(500), "verifier": hidden(200), "renew": maybe_hidden})), &object(&["key", "until", "renew"], json!({"key": hidden(4000), "until": time, "renew": maybe_hidden})), "Nothing", "Exchanges it at GitHub"),
                "githubapp.app.pass": op("outbound", me, "Make a key for one repository", &object(&["repo", "id", "seen", "send", "workflows"], json!({"repo": s(200), "id": whole, "seen": {"type": "array", "items": whole}, "send": flag, "workflows": flag})), &object(&["key"], json!({"key": hidden(4000)})), "Nothing", "Asks GitHub for the key"),
                "githubapp.app.sign_out": op("outbound", me, "End the app's right to act as a person", &object(&["key"], json!({"key": hidden(4000)})), &object(&["ended"], json!({"ended": flag})), "Nothing", "Ends it at GitHub")
            }
        }))
        .expect("a valid manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("githubapp.about", |tx, _| {
            let mut out = json!({"ready": false, "may_set_up": tx.holds(MANAGE)?, "signed_in": false});
            let Some(a) = app(tx)? else { return Ok(out) };
            out["ready"] = json!(true);
            for k in ["name", "owner", "for_others"] {
                out[k] = a[k].clone();
            }
            out["install_url"] = json!(format!("{SITE}/apps/{}/installations/new", text(&a, "slug")));
            if out["may_set_up"] == true {
                out["manage_url"] = json!(format!("{SITE}/settings/apps/{}", text(&a, "slug")));
            }
            // a sign-in belongs to the app it was made with
            if let Some(is) = tx.get(PEOPLE, &me(tx))?.filter(|d| d.body["client"] == a["client"]) {
                let ended = is.body["ended"] == true;
                out["signed_in"] = json!(!ended);
                out["account"] = is.body["account"].clone();
                if ended {
                    out["again"] = json!(true);
                }
            }
            Ok(out)
        });
        b.op("githubapp.setup", |tx, i| {
            if app(tx)?.is_some() {
                return Err(why(Category::Conflict, "githubapp.set_up_already", "GitHub is set up here already: remove that first"));
            }
            let back = text(&i, "back");
            if !safe_address(back) {
                return Err(why(Category::Invalid, "githubapp.bad_address", "The way back must be an https address without a question mark, or one on this computer"));
            }
            let others = i["for_others"] == true;
            let state = begin(tx, "setup", json!({"back": back, "for_others": others}))?;
            let manifest = json!({"name": i["name"], "url": back, "redirect_url": back, "callback_urls": [back], "setup_url": back, "public": others, "request_oauth_on_install": false,
                "default_permissions": {"contents": "write", "metadata": "read", "workflows": "write"}});
            Ok(json!({"url": format!("{SITE}/settings/apps/new?state={state}"), "manifest": manifest.to_string(), "state": state}))
        });
        b.op("githubapp.sign_in", |tx, _| {
            let a = app(tx)?.ok_or_else(not_set_up)?;
            let state = begin(tx, "sign_in", json!({}))?;
            let verifier = format!("{}{}", tx.new_id(), tx.new_id());
            tx.set_secret("verifier", &verifier)?;
            Ok(json!({"url": format!("{SITE}/login/oauth/authorize?client_id={}&redirect_uri={}&state={state}&code_challenge={}&code_challenge_method=S256", enc(text(&a, "client")), enc(text(&a, "back")), sha256(&verifier))}))
        });
        b.op("githubapp.state.take", |tx, i| {
            let id = sha256(text(&i, "state"));
            let d = tx.get(STATES, &id)?.ok_or_else(old_link)?;
            tx.delete(STATES, &id)?;
            // what is refused here is used up all the same, so nothing fails before the answer
            let ok = d.body["until"].as_i64().unwrap_or(0) >= tx.now() && (d.body["what"] != "setup" || (tx.holds(MANAGE)? && app(tx)?.is_none()));
            let mut out = json!({"what": if ok { text(&d.body, "what") } else { "" }});
            for k in ["back", "for_others"] {
                if let Some(v) = d.body.get(k) {
                    out[k] = v.clone();
                }
            }
            Ok(out)
        });
        b.outbound("githubapp.finish", |cx, i| finish(cx, &i));
        b.op("githubapp.keep", |tx, i| {
            let a = app(tx)?.ok_or_else(not_set_up)?;
            let id = me(tx);
            tx.put(PEOPLE, &id, json!({"account": i["account"], "client": a["client"], "ended": false}), Expect::Any)?;
            tx.set_secret("sign-in", &json!({"key": i["key"], "until": i["until"], "renew": i["renew"]}).to_string())?;
            tx.delete_secret("verifier")?;
            Ok(json!({}))
        });
        b.op("githubapp.ended", |tx, _| {
            if let Some(mut d) = tx.get(PEOPLE, &me(tx))? {
                d.body["ended"] = json!(true);
                let id = me(tx);
                tx.put(PEOPLE, &id, d.body, Expect::Any)?;
            }
            tx.delete_secret("sign-in")?;
            Ok(json!({}))
        });
        b.op("githubapp.drop", |tx, _| {
            if tx.get(PEOPLE, &me(tx))?.is_some() {
                let id = me(tx);
                tx.delete(PEOPLE, &id)?;
            }
            tx.delete_secret("sign-in")?;
            tx.delete_secret("verifier")?;
            Ok(json!({}))
        });
        b.outbound("githubapp.sign_out", |cx, _| {
            let ended = match key(cx) {
                Ok(k) => cx.call_as_self("githubapp.app.sign_out", json!({"key": k})).is_ok_and(|r| r["ended"] == true),
                // it had ended there before
                Err(e) => e.reason.as_deref() == Some("githubapp.sign_in_again"),
            };
            cx.call("githubapp.drop", json!({}))?;
            Ok(json!({"ended_there": ended}))
        });
        b.outbound("githubapp.forget", |cx, _| cx.call_as_self("githubapp.app.drop", json!({})));
        b.outbound("githubapp.repos", |cx, _| {
            let key = key(cx)?;
            let (seen, mut cut) = all(cx, &key, "/user/installations", "installations", 1)?;
            let mut repos = vec![];
            for x in seen.iter().filter_map(|x| x["id"].as_u64()) {
                let (rows, more) = all(cx, &key, &format!("/user/installations/{x}/repositories"), "repositories", 5)?;
                cut |= more;
                repos.extend(rows.iter().map(|r| json!({"repo": text(r, "full_name"), "private": r["private"] == true, "branch": text(r, "default_branch"), "updated": text(r, "updated_at"), "send": r["permissions"]["push"] == true})));
            }
            repos.sort_by(|a, b| text(b, "updated").cmp(text(a, "updated")));
            Ok(json!({"repos": repos, "cut": cut, "installed": !seen.is_empty()}))
        });
        b.outbound("githubapp.holds", |cx, i| {
            let commit = text(&i, "commit");
            if commit.len() != 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(missing());
            }
            let key = key(cx)?;
            let got = ask(cx, "GET", &format!("{}/compare/{commit}...{}", repo_path(text(&i, "repo"))?, enc(text(&i, "branch"))), &format!("Bearer {key}"), None)?;
            match got.status {
                200 => Ok(json!({"holds": (["ahead", "identical"].contains(&text(&got.body, "status")))})),
                404 => Ok(json!({"holds": false})),
                _ => Err(unreachable()),
            }
        });
        b.op("githubapp.permit", |tx, i| {
            let person = tx.who().acting_for.clone().filter(|p| !p.is_empty()).ok_or_else(no_permit)?;
            let now = tx.now();
            for d in tx.query(PERMITS, &Query::new().limit(100))?.items {
                if d.body["until"].as_i64().unwrap_or(0) < now {
                    tx.delete(PERMITS, &d.id)?;
                }
            }
            let id = format!("{}{}", tx.new_id(), tx.new_id());
            tx.put(PERMITS, &sha256(&id), json!({"for": person, "until": now + PERMIT, "repo": i["repo"], "need": i["need"], "workflows": i["workflows"] == true}), Expect::Absent)?;
            Ok(json!({"permit": id}))
        });
        b.op("githubapp.permit.take", |tx, i| {
            let id = sha256(text(&i, "permit"));
            let d = tx.get(PERMITS, &id)?.filter(|d| d.body["for"] == json!(tx.who().subject) && d.body["until"].as_i64().unwrap_or(0) >= tx.now()).ok_or_else(no_permit)?;
            tx.delete(PERMITS, &id)?;
            Ok(json!({"repo": d.body["repo"], "need": d.body["need"], "workflows": d.body["workflows"] == true}))
        });
        b.outbound("githubapp.pass", |cx, i| pass(cx, &i));
        b.outbound("githubapp.pass.end", |cx, i| {
            let got = ask(cx, "DELETE", &format!("{API}/installation/token"), &format!("Bearer {}", text(&i, "key")), None)?;
            // one that GitHub no longer knows has ended
            Ok(json!({"ended": got.good() || got.status == 401}))
        });
        b.op("githubapp.app.keep", |tx, i| {
            tx.put(APP, "app", json!({"client": i["client"], "slug": i["slug"], "name": i["name"], "owner": text(&i, "owner"), "for_others": i["for_others"], "back": i["back"]}), Expect::Absent)?;
            tx.set_secret("app", &json!({"client": i["client"], "secret": i["secret"], "pem": i["pem"], "back": i["back"]}).to_string())?;
            Ok(json!({}))
        });
        b.op("githubapp.app.drop", |tx, _| {
            if tx.get(APP, "app")?.is_some() {
                tx.delete(APP, "app")?;
            }
            tx.delete_secret("app")?;
            Ok(json!({}))
        });
        b.outbound("githubapp.app.exchange", |cx, i| {
            let Own { client, secret, back, .. } = own(cx)?;
            let mut words = vec![("client_id", client), ("client_secret", secret)];
            if let Some(renew) = i["renew"].as_str() {
                words.extend([("grant_type", "refresh_token".into()), ("refresh_token", renew.into())]);
            } else {
                words.extend([("code", text(&i, "code").into()), ("code_verifier", text(&i, "verifier").into()), ("redirect_uri", back)]);
            }
            let body = words.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect::<Vec<_>>().join("&");
            given(&ask(cx, "POST", &format!("{SITE}/login/oauth/access_token"), "", Some((FORM, body)))?.body, cx.now())
        });
        b.outbound("githubapp.app.pass", |cx, i| {
            let Own { client, pem, .. } = own(cx)?;
            let me = word(&client, &pem, cx.now())?;
            let found = ask(cx, "GET", &format!("{}/installation", repo_path(text(&i, "repo"))?), &me, None)?;
            let at = found.body["id"].as_u64().filter(|id| found.good() && i["seen"].as_array().is_some_and(|s| s.contains(&json!(id)))).ok_or_else(not_installed)?;
            let mut may = json!({"contents": if i["send"] == true { "write" } else { "read" }});
            if i["send"] == true && i["workflows"] == true {
                may["workflows"] = json!("write");
            }
            let made = ask(cx, "POST", &format!("{API}/app/installations/{at}/access_tokens"), &me, Some((JSON, json!({"repository_ids": [i["id"]], "permissions": may}).to_string())))?;
            let key = Some(text(&made.body, "token")).filter(|k| made.good() && !k.is_empty()).ok_or_else(not_installed)?;
            Ok(json!({"key": key}))
        });
        b.outbound("githubapp.app.sign_out", |cx, i| {
            let Own { client, secret, .. } = own(cx)?;
            let got = ask(cx, "DELETE", &format!("{API}/applications/{}/grant", enc(&client)), &basic(&client, &secret), Some((JSON, json!({"access_token": i["key"]}).to_string())))?;
            Ok(json!({"ended": got.good()}))
        });
    }
}
