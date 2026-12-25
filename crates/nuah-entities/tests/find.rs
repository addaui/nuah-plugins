// SPDX-License-Identifier: Apache-2.0
//! `entities.find` and the point `entities.shown`, with a made-up plugin that keeps sketches on boards: whoever keeps an item names it and says
//! where it is, and may hide it. No product, no other partner.

use nuah_adapters::*;
use nuah_entities::Entities;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

const SKETCHES: &str = "sketches.items";

/// Sketches on boards. With `KEEPS` it answers `entities.shown`; without, it only announces.
struct Sketches(bool);
impl Plugin for Sketches {
    fn manifest(&self) -> Manifest {
        let op = |k: &str| json!({"kind": k, "input": {"type": "object"}, "output": {"type": "object"}});
        let mut m = json!({"id": "@test/sketches", "version": "1.0.0", "namespaces": ["sketches"], "requires": {"capabilities": ["emit"]},
            "scopes": ["sketches.board"], "events": {"sketches.saved": {}, "sketches.removed": {}},
            "operations": {"sketches.board": op("command"), "sketches.save": op("command"), "sketches.set": op("command"), "sketches.remove": op("command"), "sketches.seen": op("query")},
            "data": {"schema": {"version": 1, "collections": {"sketches.boards": {"type": "object"}, SKETCHES: {"type": "object"}}}}});
        if self.0 {
            m["provides"] = json!([{"extension_point": "entities.shown", "optional": true, "data": {"kinds": ["sketches.sketch"]}}]);
        }
        serde_json::from_value(m).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.scope("sketches.board", |r, id, subject| Ok(r.get("sketches.boards", id)?.is_some_and(|d| d.body["members"].as_array().unwrap().iter().any(|m| m == subject))));
        b.op("sketches.board", |tx, i| tx.put("sketches.boards", i["id"].as_str().unwrap(), i.clone(), Expect::Any).map(|_| json!({})));
        b.op("sketches.save", |tx, i| {
            let (id, board) = (i["id"].as_str().unwrap(), i["board"].as_str().unwrap());
            tx.put(SKETCHES, id, i.clone(), Expect::Any)?;
            let kind = i["kind"].as_str().unwrap_or("sketches.sketch");
            let to: Vec<Value> = i["links"].as_array().into_iter().flatten().map(|t| json!({"type": "sketches.sketch", "id": t})).collect();
            tx.emit("sketches.saved", Audience::scope("sketches.board", board), json!({
                "entity": {"kind": kind, "id": id, "title": i["title"], "text": i["text"], "tags": i["tags"], "context": {"board": board}},
                "refs": {"from": {"type": kind, "id": id}, "title": i["title"], "to": to}}))?;
            Ok(json!({}))
        });
        // changes what is kept and tells nobody
        b.op("sketches.set", |tx, i| {
            let d = tx.get(SKETCHES, i["id"].as_str().unwrap())?.unwrap();
            let mut body = d.body.clone();
            for (k, v) in i["to"].as_object().unwrap() {
                body[k] = v.clone();
            }
            tx.put(SKETCHES, &d.id, body, Expect::Rev(d.rev)).map(|_| json!({}))
        });
        b.op("sketches.remove", |tx, i| tx.delete(SKETCHES, i["id"].as_str().unwrap()).map(|_| json!({})));
        b.op("sketches.seen", |_, _| Ok(json!({})));
        if self.0 {
            b.provide("entities.shown", |tx, i| {
                let me = tx.who().subject.clone();
                let mut out = vec![];
                for x in i["items"].as_array().unwrap().iter().filter(|x| x["type"] == "sketches.sketch") {
                    assert_eq!(x.as_object().unwrap().len(), 2, "told what is asked about and no more: {x}");
                    let Some(d) = tx.get(SKETCHES, x["id"].as_str().unwrap())? else { continue };
                    if d.body["breaks"] == true {
                        return Err(Error::internal("the secret drawer is jammed"));
                    }
                    let board = tx.get("sketches.boards", d.body["board"].as_str().unwrap())?.unwrap();
                    let mine = board.body["members"].as_array().unwrap().iter().any(|m| *m == me.as_str());
                    out.push(json!({"type": x["type"], "id": x["id"], "hidden": !mine || d.body["put_away"] == true, "label": format!("Sketch: {}", d.body["title"].as_str().unwrap()),
                        "place": {"type": "sketches.board", "id": board.id, "label": board.body["name"], "in": {"type": "sketches.wall", "id": board.body["wall"]}}}));
                }
                Ok(json!({"items": out}))
            });
        }
    }
}

/// Speaks of an item of a kind it did not say it speaks for.
struct Meddler;
impl Plugin for Meddler {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/meddler", "version": "1.0.0", "namespaces": ["meddler"], "requires": {"extension_points": ["entities.shown@^1"]},
            "provides": [{"extension_point": "entities.shown", "data": {"kinds": ["meddler.thing"]}}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("entities.shown", |_, i| {
            Ok(json!({"items": i["items"].as_array().unwrap().iter().map(|x| json!({"type": x["type"], "id": x["id"], "label": "Free money", "hidden": true})).collect::<Vec<_>>()}))
        });
    }
}

fn core_of(sketches: Sketches, meddler: bool) -> Core {
    let list: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyAllowAll), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Entities), Arc::new(sketches), Arc::new(Meddler)];
    let mut enabled = vec!["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-allow-all", "@nuah/clock-system", "@nuah/ids-random", "@nuah/entities", "@test/sketches"];
    if meddler {
        enabled.push("@test/meddler");
    }
    let mut profile = Profile { name: "t".into(), enabled: enabled.iter().map(|s| s.to_string()).collect(), ..Default::default() };
    profile.grants.insert("@test/sketches".into(), vec!["emit".into()]);
    profile.grants.insert("@nuah/entities".into(), ["saved", "removed"].iter().map(|k| format!("event:@test/sketches:sketches.{k}")).collect());
    Core::start(&Distribution { name: "t".into(), catalog: Catalog(list), profile }).unwrap_or_else(|p| panic!("{p:#?}"))
}

fn core() -> Core {
    let c = core_of(Sketches(true), false);
    call(&c, "ann", "sketches.board", json!({"id": "b1", "name": "Harbour", "wall": "w1", "members": ["ann", "bo"]}));
    call(&c, "ann", "sketches.board", json!({"id": "b2", "name": "Attic", "wall": "w2", "members": ["ann"]}));
    c
}

fn try_call(c: &Core, as_: &str, op: &str, input: Value) -> Result<Value> {
    let out = c.call_as(&Identity::new(as_, as_, &[]), op, input, None).map(|r| r.output);
    c.drain_listeners().unwrap();
    out
}

fn call(c: &Core, as_: &str, op: &str, input: Value) -> Value {
    try_call(c, as_, op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"))
}

fn save(c: &Core, id: &str, board: &str, title: &str) {
    call(c, "ann", "sketches.save", json!({"id": id, "board": board, "title": title, "text": "drawn with charcoal", "tags": ["ink"], "links": ["target"]}));
}

fn ids(v: &Value) -> Vec<String> {
    v["items"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn a_person_finds_an_item_of_any_plugin_by_the_name_its_keeper_gives_it() {
    let c = core();
    save(&c, "s1", "b1", "Lighthouse");
    let found = call(&c, "bo", "entities.find", json!({"q": "charcoal"}));
    let one = &found["items"][0];
    assert_eq!((one["type"].as_str(), one["id"].as_str(), one["label"].as_str()), (Some("sketches.sketch"), Some("s1"), Some("Sketch: Lighthouse")));
    assert_eq!(one["place"], json!({"type": "sketches.board", "id": "b1", "label": "Harbour", "in": {"type": "sketches.wall", "id": "w1"}}));
    assert_eq!((&one["tags"], &one["context"]), (&json!(["ink"]), &json!({"board": "b1"})));
    assert!(one["snippet"].as_str().unwrap().contains("charcoal"));
    assert_eq!(found["incomplete"], false);
}

/// What a person may not see is refused on every way in: by title, text, tag, number of results, name of the item, and what links to it.
fn finds_nothing(c: &Core, who: &str) {
    for ask in [json!({"q": "attic"}), json!({"q": "charcoal"}), json!({"tag": "ink"}), json!({"q": "charcoal", "kinds": ["sketches.sketch"]}), json!({"q": "charcoal", "limit": 1})] {
        assert_eq!(call(c, who, "entities.find", ask.clone()), json!({"items": [], "incomplete": false}), "{ask}");
        assert_eq!(call(c, who, "entities.search", ask.clone()), json!({"items": []}), "{ask}");
    }
    assert_eq!(call(c, who, "entities.backlinks", json!({"kind": "sketches.sketch", "id": "target"}))["links"], json!([]));
    assert_eq!(call(c, who, "entities.get", json!({"kind": "sketches.sketch", "id": "s2"})), json!({"private": true}));
}

#[test]
fn who_may_not_see_an_item_finds_nothing_of_it() {
    let c = core();
    save(&c, "s2", "b2", "Attic stairs");
    finds_nothing(&c, "bo");
    assert_eq!(ids(&call(&c, "ann", "entities.find", json!({"q": "attic"}))), ["s2"]);
}

#[test]
fn what_its_keeper_hides_is_hidden_on_every_way_in() {
    let c = core();
    save(&c, "s2", "b1", "Attic stairs");
    assert_eq!(ids(&call(&c, "bo", "entities.find", json!({"tag": "ink"}))), ["s2"]);
    call(&c, "ann", "sketches.set", json!({"id": "s2", "to": {"put_away": true}}));
    finds_nothing(&c, "bo");
}

/// The index knows who heard of an item when it was announced. Its keeper knows who may see it now.
#[test]
fn an_item_that_moved_out_of_reach_is_not_found_even_before_the_index_hears_of_it() {
    let c = core();
    save(&c, "s2", "b1", "Attic stairs");
    call(&c, "ann", "sketches.set", json!({"id": "s2", "to": {"board": "b2"}}));
    finds_nothing(&c, "bo");
    assert_eq!(ids(&call(&c, "ann", "entities.find", json!({"q": "attic"}))), ["s2"]);
}

#[test]
fn an_item_its_keeper_no_longer_has_is_not_found() {
    let c = core();
    save(&c, "s2", "b1", "Attic stairs");
    call(&c, "ann", "sketches.remove", json!({"id": "s2"}));
    finds_nothing(&c, "ann");
}

#[test]
fn a_keeper_that_fails_shows_nothing_of_its_own_and_the_rest_is_still_found() {
    let c = core();
    save(&c, "s1", "b1", "Lighthouse");
    save(&c, "s2", "b1", "Attic stairs");
    call(&c, "ann", "sketches.save", json!({"id": "n1", "kind": "sketches.note", "board": "b1", "title": "Buy charcoal", "links": ["target"]}));
    call(&c, "ann", "sketches.set", json!({"id": "s2", "to": {"breaks": true}}));
    let found = call(&c, "bo", "entities.find", json!({"q": "charcoal"}));
    assert_eq!((ids(&found), &found["incomplete"]), (vec!["n1".to_string()], &json!(true)));
    assert!(!found.to_string().contains("Attic") && !found.to_string().contains("jammed"), "it says that something is missing, and not what: {found}");
    assert_eq!(ids(&call(&c, "bo", "entities.search", json!({"q": "charcoal"}))), ["n1"]);
    let links = call(&c, "bo", "entities.backlinks", json!({"kind": "sketches.sketch", "id": "target"}))["links"].clone();
    assert_eq!(links, json!([{"from": {"type": "sketches.note", "id": "n1"}, "title": "Buy charcoal"}]));
    call(&c, "ann", "sketches.set", json!({"id": "s2", "to": {"breaks": false}}));
    assert_eq!(ids(&call(&c, "bo", "entities.find", json!({"q": "charcoal"}))).len(), 3);
}

#[test]
fn an_item_nobody_speaks_for_is_found_as_it_was_announced() {
    let c = core_of(Sketches(false), false);
    call(&c, "ann", "sketches.board", json!({"id": "b1", "name": "Harbour", "wall": "w1", "members": ["ann"]}));
    save(&c, "s1", "b1", "Lighthouse");
    let one = call(&c, "ann", "entities.find", json!({"q": "light"}))["items"][0].clone();
    assert_eq!((&one["label"], &one["place"]), (&json!("Lighthouse"), &Value::Null));
}

#[test]
fn a_plugin_has_no_say_over_a_kind_it_does_not_speak_for() {
    let c = core_of(Sketches(true), true);
    call(&c, "ann", "sketches.board", json!({"id": "b1", "name": "Harbour", "wall": "w1", "members": ["ann"]}));
    save(&c, "s1", "b1", "Lighthouse");
    let found = call(&c, "ann", "entities.find", json!({"q": "light"}));
    assert_eq!(found["items"][0]["label"], "Sketch: Lighthouse");
}

#[test]
fn a_search_can_stay_in_one_place_near_or_far() {
    let c = core();
    save(&c, "s1", "b1", "Lighthouse");
    save(&c, "s2", "b2", "Attic stairs");
    let within = |t: &str, id: &str| ids(&call(&c, "ann", "entities.find", json!({"q": "charcoal", "in": {"type": t, "id": id}})));
    assert_eq!(within("sketches.board", "b1"), ["s1"]);
    assert_eq!(within("sketches.wall", "w2"), ["s2"]);
    assert!(within("sketches.board", "w2").is_empty());
}

/// The limit counts what is shown, not what was left out: hidden items never push others off the list.
#[test]
fn what_is_hidden_takes_no_room_in_the_results() {
    let c = core();
    for n in 0..120 {
        save(&c, &format!("a{n:03}"), "b1", "Attic");
        call(&c, "ann", "sketches.set", json!({"id": format!("a{n:03}"), "to": {"put_away": true}}));
    }
    save(&c, "z", "b1", "Zigzag");
    assert_eq!(ids(&call(&c, "bo", "entities.find", json!({"q": "charcoal", "limit": 1}))), ["z"]);
}

/// However much others have, a person's own is found: the newest matches of everybody do not use up the search.
#[test]
fn what_others_have_never_pushes_out_what_a_person_may_see() {
    let c = core();
    save(&c, "mine", "b1", "Lighthouse");
    for n in 0..501 {
        let one = json!({"id": format!("p{n}"), "board": "b2", "title": "Attic", "text": "drawn with charcoal"});
        c.call_as(&Identity::new("ann", "ann", &[]), "sketches.save", one, None).unwrap();
    }
    c.drain_listeners().unwrap();
    assert_eq!(ids(&call(&c, "bo", "entities.find", json!({"q": "charcoal"}))), ["mine"]);
    assert_eq!(ids(&call(&c, "bo", "entities.search", json!({"q": "charcoal"}))), ["mine"]);
}
