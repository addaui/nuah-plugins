// SPDX-License-Identifier: Apache-2.0
//! Pictures with a person's OWN key. The pretend plugin here keeps connections, each with an address and a sealed key of one person, and is
//! the whole of what a real one has to do to make pictures: copy its four operations and its collection of passes.
mod common;
use common::*;
use nuah_adapters::{NetPublic, SecretsFile};
use nuah_kernel::*;
use nuah_pictures::Pictures;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const MINUTES: i64 = 5 * 60_000;

struct Connections;
impl Plugin for Connections {
    fn manifest(&self) -> Manifest {
        let any = json!({"type": "object"});
        let pass = json!({"type": "string", "x-secret": true});
        let op = |kind: &str, permission: &str, input: &Value, output: &Value| json!({"kind": kind, "permission": permission, "input": input, "output": output});
        serde_json::from_value(json!({"id": "@test/connections", "version": "1.0.0", "namespaces": ["conn"],
            "requires": {"extension_points": ["pictures.maker@^1"], "capabilities": ["net", "secrets"], "ports": ["net", "secrets"]},
            // only who asks makers may give a pass; no person holds this role
            "permissions": {"conn.use": {"default": ["member"]}, "conn.pass": {"default": ["plugin:@nuah/pictures"]}},
            "provides": [{"extension_point": "pictures.maker", "operations": ["conn.models", "conn.make", "conn.pass"],
                "data": {"id": "own", "title": {"en": "Your connections"}, "runs_as": "person", "models_op": "conn.models", "make_op": "conn.make", "pass_op": "conn.pass"}}],
            "data": {"schema": {"version": 1, "collections": {
                "conn.mine": {"type": "object", "per_subject": true, "x-refs": "complete", "properties": {"address": {"type": "string"}}},
                "conn.passes": {"type": "object", "x-refs": "complete", "x-lifecycle": "temporary", "x-expires": "until", "required": ["person", "terms", "until"],
                    "properties": {"person": {"type": "string"}, "terms": {"type": "string"}, "until": {"type": "integer", "index": true}}}}}},
            "operations": {
                "conn.connect": op("command", "conn.use", &any, &any),
                "conn.where": op("query", "conn.use", &any, &any),
                "conn.models": op("outbound", "conn.use", &any, &any),
                "conn.pass": op("command", "conn.pass", &any, &json!({"type": "object", "properties": {"pass": pass}})),
                "conn.spend": op("command", "conn.use", &json!({"type": "object", "properties": {"pass": pass, "terms": {"type": "string"}}}), &any),
                "conn.make": op("outbound", "conn.use", &json!({"type": "object", "properties": {"pass": pass}, "additionalProperties": true}), &any)}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("pictures.maker", |_, _| Ok(json!({})));
        b.op("conn.connect", |tx, i| {
            let d = tx.create("conn.mine", json!({"address": i["address"]}))?;
            tx.set_secret(&d.id, i["key"].as_str().unwrap())?;
            Ok(json!({"id": d.id}))
        });
        b.op("conn.where", |tx, i| Ok(json!({"address": tx.get("conn.mine", i["id"].as_str().unwrap())?.ok_or_else(|| Error::not_found("connection"))?.body["address"]})));
        b.outbound("conn.models", |_, _| Ok(json!({"models": [{"id": "draw", "max_count": 4, "max_from": 1, "options": {"quality": {"values": ["low", "high"]}}}]})));
        b.op("conn.pass", |tx, i| {
            // who it is for is what the platform says, not what anybody writes
            let person = tx.who().acting_for.clone().ok_or_else(|| Error::denied("nobody to make this for"))?;
            let now = tx.now();
            for old in tx.query("conn.passes", &Query::new().lt("until", now).limit(100))?.items {
                tx.delete("conn.passes", &old.id)?;
            }
            Ok(json!({"pass": tx.create("conn.passes", json!({"person": person, "terms": i.to_string(), "until": now + MINUTES}))?.id}))
        });
        b.op("conn.spend", |tx, i| {
            let no = || Error::reason(Category::Denied, "conn.no_pass", "pictures are asked for through pictures.make");
            let d = tx.get("conn.passes", i["pass"].as_str().unwrap_or(""))?.ok_or_else(no)?;
            if d.body["person"] != tx.who().subject.as_str() || d.body["terms"] != i["terms"] || d.body["until"].as_i64().unwrap_or(0) < tx.now() {
                return Err(no());
            }
            tx.delete("conn.passes", &d.id)?;
            Ok(json!({}))
        });
        b.outbound("conn.make", |cx, i| {
            let unpaid = |e: Error| e.with_params(json!({"charged": false}));
            cx.call("conn.spend", json!({"pass": i["pass"].as_str().unwrap_or(""), "terms": terms(&i).to_string()})).map_err(unpaid)?;
            // the one connection there is; a real plugin finds it in the model's id
            let id = i["prompt"].as_str().unwrap().split(' ').next_back().unwrap();
            let address = cx.call("conn.where", json!({"id": id})).map_err(unpaid)?["address"].as_str().unwrap().to_string();
            let key = cx.secret(id)?.ok_or_else(|| unpaid(Error::not_found("key")))?;
            let mut req = NetRequest::get(&format!("{address}/images")).header("authorization", &format!("Bearer {key}"));
            req.method = "POST".into();
            req.body = Some(json!({"model": i["model"], "options": i["options"]}).to_string().into_bytes());
            let r = cx.net()?.fetch(&req)?;
            Ok(serde_json::from_slice(&r.body).unwrap())
        });
    }
}

/// Where the pretend product keeps the key that seals the others.
fn sealed() -> (&'static str, Value) {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    ("@nuah/secrets-file", json!({"key_file": std::env::temp_dir().join(format!("nuah-pictures-{}-{n}", std::process::id()))}))
}
fn world(more: Vec<Arc<dyn Plugin>>) -> World {
    let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(NetPublic { allow_private: true }), Arc::new(SecretsFile), Arc::new(Pictures), Arc::new(Connections)];
    all.extend(more);
    World::of(all, &[sealed()])
}
fn connect(w: &World, n: &str, s: &Served) -> String {
    w.ok(n, "conn.connect", json!({"address": s.address, "key": format!("key-of-{n}")}))["id"].as_str().unwrap().into()
}

#[test]
fn each_person_pays_with_their_own_key() {
    let s = serve("200 OK", json!({"pictures": [picture(1)], "cost": {"amount": 0.1, "currency": "USD"}}));
    let u = Usage::default();
    let w = world(vec![Arc::new(u.clone())]);
    for n in ["ada", "sam"] {
        let id = connect(&w, n, &s);
        let r = w.ok(n, "pictures.make", json!({"prompt": format!("a boat {id}"), "options": {"quality": "high"}}));
        assert_eq!((&r["pictures"], &r["model"]), (&json!([picture(1)]), &json!("own/draw")));
        assert!(!r.to_string().contains("key-of"));
    }
    let got = s.got.lock().unwrap();
    assert!(got[0].0.contains("Bearer key-of-ada") && got[1].0.contains("Bearer key-of-sam"));
    let kept = u.0.lock().unwrap().clone();
    assert_eq!((&kept[0]["by"], &kept[0]["shared"], kept.len()), (&json!("ada"), &json!(false), 2), "her own money counts as hers alone");
}

#[test]
fn nobody_goes_round_the_limits_to_the_maker() {
    let s = serve("200 OK", json!({"pictures": [picture(1)]}));
    let w = world(vec![Arc::new(Budgets(Arc::new(Mutex::new(Some(false)))))]);
    let id = connect(&w, "ada", &s);
    let prompt = format!("a boat {id}");
    assert_eq!(why(w.call("ada", "pictures.make", json!({"prompt": prompt}))), "pictures.over_budget");
    let order = json!({"model": "draw", "prompt": prompt, "count": 1});
    assert_eq!(why(w.call("ada", "conn.make", order.clone())), "conn.no_pass");
    for role in ["member", "admin"] {
        let e = w.core.call_as(&Identity::new("ada", "ada", &[role]), "conn.pass", terms(&order), None).map(|_| ()).unwrap_err();
        assert_eq!(e.category, Category::Denied, "{role}");
    }
    assert!(s.got.lock().unwrap().is_empty());
}

/// A pass that got out is still for one person, one order and one time.
#[test]
fn a_pass_holds_for_this_person_this_order_and_once() {
    let s = serve("200 OK", json!({"pictures": [picture(1)]}));
    let plugins: Vec<Arc<dyn Plugin>> = vec![Arc::new(NetPublic { allow_private: true }), Arc::new(SecretsFile), Arc::new(Pictures), Arc::new(Connections), Arc::new(Leak)];
    let w = World::with(plugins, &[sealed()], &[("conn.pass", "plugin:@test/leak")]);
    let id = connect(&w, "ada", &s);
    let order = json!({"model": "draw", "prompt": format!("a boat {id}"), "count": 1});
    let make = |n: &str, pass: &Value, change: Value| {
        let mut o = order.clone();
        o["pass"] = pass.clone();
        o.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
        w.call(n, "conn.make", o)
    };
    let pass = || w.ok("ada", "leak.pass", terms(&order))["pass"].clone();
    let p = pass();
    for (n, change) in [("sam", json!({})), ("ada", json!({"count": 4})), ("ada", json!({"model": "dear"})), ("ada", json!({"options": {"quality": "high"}})), ("ada", json!({"mask": picture(1)}))] {
        assert_eq!(why(make(n, &p, change.clone())), "conn.no_pass", "{n} {change}");
    }
    let all: Vec<bool> = std::thread::scope(|t| {
        let all: Vec<_> = (0..6).map(|_| t.spawn(|| make("ada", &p, json!({})).is_ok())).collect();
        all.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!((all.iter().filter(|ok| **ok).count(), s.got.lock().unwrap().len()), (1, 1), "used at once by six, it pays once");
    let late = pass();
    w.clock.advance(MINUTES + 1);
    assert_eq!(why(make("ada", &late, json!({}))), "conn.no_pass");
}

/// Stands where @nuah/pictures stands and hands the pass out, which the real one never does.
struct Leak;
impl Plugin for Leak {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/leak", "version": "1.0.0", "namespaces": ["leak"], "requires": {"capabilities": ["call:@test/connections:conn.pass"]},
            "permissions": {"leak.use": {"default": ["member"]}},
            "operations": {"leak.pass": {"kind": "outbound", "permission": "leak.use", "input": {"type": "object"}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound("leak.pass", |cx, i| cx.call_as_self("conn.pass", i));
    }
}
