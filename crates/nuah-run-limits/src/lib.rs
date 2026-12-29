// SPDX-License-Identifier: Apache-2.0
//! `@nuah/run-limits`: how much work goes on at once, and a fair line for the rest. It knows only names of work and of whoever it is for. The
//! line is kept in memory on purpose: after a restart no work goes on, so every place is free.
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

/// Work that waits asks again and again; one that has not for this long has gone.
const GONE: i64 = 15_000;

struct Work {
    name: String,
    who: String,
    /// When a place comes back by itself, or when whoever waits counts as gone.
    until: i64,
}
#[derive(Default)]
struct Line {
    working: Vec<Work>,
    waiting: Vec<Work>,
}
struct Most {
    at_once: usize,
    for_one: usize,
    waiting: usize,
}
fn most(s: &Value) -> Most {
    let n = |k: &str, or: u64| s[k].as_u64().unwrap_or(or) as usize;
    Most { at_once: n("at_once", 4), for_one: n("for_one", 2), waiting: n("waiting", 20) }
}

impl Line {
    fn clear(&mut self, now: i64) {
        self.working.retain(|w| w.until > now);
        self.waiting.retain(|w| w.until > now);
    }
    /// Nothing when it goes, or its place in the line. An error when the line is full.
    fn take(&mut self, name: &str, who: &str, ms: i64, now: i64, most: &Most) -> std::result::Result<Option<usize>, ()> {
        self.clear(now);
        if self.working.iter().any(|w| w.name == name) {
            return Ok(None);
        }
        let place = match self.waiting.iter().position(|w| w.name == name) {
            Some(at) => {
                self.waiting[at].until = now + GONE;
                at
            }
            None => {
                self.waiting.push(Work { name: name.into(), who: who.into(), until: now + GONE });
                self.waiting.len() - 1
            }
        };
        // a free place belongs to the first in line who may have it, also while they have not asked again yet
        let mut going: Vec<&str> = self.working.iter().map(|w| w.who.as_str()).collect();
        for (at, w) in self.waiting.iter().enumerate() {
            let goes = going.len() < most.at_once && going.iter().filter(|g| **g == w.who).count() < most.for_one;
            if at == place {
                if goes {
                    let mut w = self.waiting.remove(at);
                    w.until = now + ms;
                    self.working.push(w);
                    return Ok(None);
                }
                break;
            }
            if goes {
                going.push(&w.who);
            }
        }
        if place >= most.waiting {
            self.waiting.remove(place);
            return Err(());
        }
        Ok(Some(place + 1))
    }
    fn give_back(&mut self, name: &str) {
        self.working.retain(|w| w.name != name);
        self.waiting.retain(|w| w.name != name);
    }
}

#[derive(Default)]
pub struct RunLimits(Arc<Mutex<Line>>);
impl Plugin for RunLimits {
    fn manifest(&self) -> Manifest {
        let obj = |p: Value, r: &[&str]| json!({"type": "object", "additionalProperties": false, "properties": p, "required": r});
        let int = json!({"type": "integer", "minimum": 0, "maximum": 9_007_199_254_740_991u64});
        let name = json!({"type": "string", "minLength": 1, "maxLength": 200});
        let number = |least: u64, or: u64, title: &str, about: &str| json!({"type": "integer", "minimum": least, "maximum": 1000, "default": or, "title": title, "description": about, "x-tier": "owner", "x-apply": "live"});
        serde_json::from_value(json!({
            "manifest": 2, "id": "@nuah/run-limits", "publisher": "nuah", "version": "0.1.0", "name": "Limits of work", "namespaces": ["limits"],
            "description": "Says how much work goes on at once, for everybody and for one person, and keeps a fair line for the rest",
            "settings_schema": obj(json!({
                "at_once": number(1, 4, "Work at once", "All people together"),
                "for_one": number(1, 2, "Work at once for one person", "So that nobody takes every place"),
                "waiting": number(0, 20, "Longest line", "Work that comes when the line is full is refused")}), &[]),
            "permissions": {
                "limits.see": {"description": "See how much work goes on and waits, without whose it is", "default": ["admin", "member"]},
                "limits.take": {"description": "Take a place for work (only plugins that have checked whose it is)", "default": ["plugin:@nuah/code-runs"]}},
            "operations": {
                "limits.take": {"kind": "outbound", "permission": "limits.take", "description": "Ask for a place: `go`, or the place in the line. Whoever waits asks again, at least every ten seconds. The place comes back with `limits.give_back`, or by itself after `ms`",
                    "input": obj(json!({"for": name, "who": name, "ms": int}), &["for", "who", "ms"]), "output": obj(json!({"go": {"type": "boolean"}, "place": int}), &["go"]),
                    "effects": {"changes": "Takes a place among the work, or in the line", "external": "Nothing", "recovery": "reversible", "undo": "limits.give_back", "retry": "safe", "cancel": "finishes"},
                    "reasons": {"limits.full": "The line is full; try again later"}},
                "limits.give_back": {"kind": "outbound", "permission": "limits.take", "description": "The work ended, or does not want to wait any more. Twice is harmless", "input": obj(json!({"for": name}), &["for"]), "output": obj(json!({}), &[]),
                    "effects": {"changes": "Frees the place", "external": "Nothing", "recovery": "irreversible", "retry": "safe", "cancel": "finishes"}},
                "limits.now": {"kind": "query", "permission": "limits.see", "description": "How much work goes on, how much waits, and how much may go on at once", "input": obj(json!({}), &[]),
                    "output": obj(json!({"working": int, "waiting": int, "most": int}), &["working", "waiting", "most"])}
            }
        }))
        .expect("a valid manifest")
    }
    fn bind(&self, b: &mut Bindings) {
        let line = |l: &Arc<Mutex<Line>>| l.clone();
        let l = line(&self.0);
        b.outbound("limits.take", move |cx, i| {
            let text = |k: &str| i[k].as_str().unwrap_or("");
            let mut l = l.lock().unwrap_or_else(|e| e.into_inner());
            let place = l.take(text("for"), text("who"), i["ms"].as_i64().unwrap_or(0), cx.now(), &most(&cx.settings()));
            let place = place.map_err(|_| Error::reason(Category::Unsupported, "limits.full", "Too much work waits already; try again later"))?;
            Ok(place.map_or(json!({"go": true}), |p| json!({"go": false, "place": p})))
        });
        let l = line(&self.0);
        b.outbound("limits.give_back", move |_, i| {
            l.lock().unwrap_or_else(|e| e.into_inner()).give_back(i["for"].as_str().unwrap_or(""));
            Ok(json!({}))
        });
        let l = line(&self.0);
        b.op("limits.now", move |tx, _| {
            let mut l = l.lock().unwrap_or_else(|e| e.into_inner());
            l.clear(tx.now());
            Ok(json!({"working": l.working.len(), "waiting": l.waiting.len(), "most": most(&tx.settings()).at_once}))
        });
    }
}
