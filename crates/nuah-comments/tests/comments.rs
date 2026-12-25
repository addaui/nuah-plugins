// SPDX-License-Identifier: Apache-2.0
//! Comments on pictures, kept by a plugin that has never heard of comments beyond one point: who sees a picture reads them, its helpers
//! write, its owner looks after them, and a picture that is thrown away takes them along.
use nuah_adapters::*;
use nuah_comments::Comments;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

/// Pictures: `ada` owns every one, `ben` may write on them, `cy` may look, and nobody else knows of them.
struct Pictures;
impl Plugin for Pictures {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/pictures", "version": "1", "namespaces": ["pictures"], "scopes": ["pictures.friends"],
            "requires": {"capabilities": ["emit"], "extension_points": ["comments.item@^1", "access.item@^1"]}, "provides": [{"extension_point": "comments.item"}, {"extension_point": "access.item", "data": {"types": ["pictures.picture"]}}],
            "events": {"pictures.updated": {}, "pictures.removed": {}},
            "operations": {"pictures.tell": {"kind": "command", "input": {"type": "object"}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.scope("pictures.friends", |_, _, who| Ok(["ada", "ben", "cy"].contains(&who)));
        b.provide("comments.item", |_, i| {
            // it does not say who may read: that was asked before
            if i["on"]["type"] != "pictures.picture" || i["on"]["id"] == "closed" {
                return Ok(Value::Null);
            }
            Ok(json!({"audience": Audience::scope("pictures.friends", "all"), "about": {"album": "summer", "comment": "not mine to say"}}))
        });
        b.provide("access.item", |tx, i| {
            let can = match tx.who().subject.as_str() {
                "ada" => json!({"can": ["see", "change", "manage"]}),
                "ben" => json!({"can": ["see", "change"]}),
                "cy" => json!({"can": ["see"]}),
                _ => Value::Null,
            };
            let items = i["items"].as_array().unwrap();
            Ok(if items[0]["type"] == "pictures.picture" { json!({"items": vec![can; items.len()]}) } else { Value::Null })
        });
        b.op("pictures.tell", |tx, i| {
            tx.emit(i["kind"].as_str().unwrap(), Audience::scope("pictures.friends", "all"), i["data"].clone())?;
            Ok(json!({}))
        });
    }
}

struct Everybody;
impl Auth for Everybody {
    fn name(&self) -> &str {
        "everybody"
    }
    fn authenticate(&self, _: &dyn DbRead, c: &str, _: Millis) -> Result<Option<Identity>> {
        Ok(Some(who(c)))
    }
}
struct EverybodyPlugin;
impl Plugin for EverybodyPlugin {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/everybody", "version": "1", "fills": "auth"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Auth(Arc::new(Everybody))))
    }
}
fn who(name: &str) -> Identity {
    Identity::new(name, name, &["member"])
}

struct World(Core, Arc<FixedClock>);
impl World {
    fn new() -> World {
        World::with(true)
    }
    fn with(pictures: bool) -> World {
        let mut on = vec!["@nuah/db-memory", "@test/everybody", "@nuah/policy-roles", "@nuah/clock-fixed", "@nuah/ids-random", "@nuah/access", "@nuah/comments"];
        if pictures {
            on.push("@test/pictures");
        }
        let clock = FixedClock::at(1_800_000_000_000);
        let catalog = Catalog(vec![Arc::new(AdapterMemory), Arc::new(EverybodyPlugin), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(nuah_access::Access), Arc::new(Comments), Arc::new(Pictures)]);
        let mut p = Profile { name: "t".into(), enabled: on.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        p.grants.insert("@nuah/comments".into(), vec!["emit".into(), "call:@nuah/access:access.may".into(), "event:@test/pictures:pictures.updated".into(), "event:@test/pictures:pictures.removed".into()]);
        p.grants.insert("@test/pictures".into(), vec!["emit".into()]);
        p.permissions.insert("comments.import".into(), vec!["mover".into()]);
        World(Core::start(&Distribution { name: "t".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>())), clock)
    }
    fn call(&self, w: &str, op: &str, i: Value) -> Result<Value> {
        self.1.advance(1000);
        self.0.call_as(&who(w), op, i, None).map(|r| r.output)
    }
    fn ok(&self, w: &str, op: &str, i: Value) -> Value {
        self.call(w, op, i.clone()).unwrap_or_else(|e| panic!("{op} {i}: {e}"))
    }
    fn why(&self, w: &str, op: &str, i: Value) -> String {
        let e = self.call(w, op, i).unwrap_err();
        e.reason.unwrap_or_else(|| format!("{:?}", e.category))
    }
    fn say(&self, w: &str, pic: &str, body: &str) -> String {
        self.ok(w, "comments.add", json!({"on": on(pic), "body": body}))["id"].as_str().unwrap().into()
    }
    fn read(&self, w: &str, i: Value) -> Vec<String> {
        self.ok(w, "comments.list", i)["comments"].as_array().unwrap().iter().map(|c| c["body"].as_str().unwrap().into()).collect()
    }
    fn settle(&self) {
        while self.0.drain_listeners().unwrap() > 0 {}
    }
}
fn on(id: &str) -> Value {
    json!({"type": "pictures.picture", "id": id})
}

#[test]
fn comments_go_on_an_item_of_a_plugin_that_only_answers_one_point() {
    let w = World::new();
    let first = w.say("ben", "p1", "Lovely");
    w.ok("ada", "comments.add", json!({"on": on("p1"), "body": "Thanks", "parent": first}));
    w.say("ada", "p2", "Another picture");
    assert_eq!(w.read("cy", json!({"on": on("p1")})), ["Lovely", "Thanks"]);
    let roots = w.ok("cy", "comments.list", json!({"on": on("p1"), "roots": true}))["comments"].clone();
    assert_eq!((roots.as_array().unwrap().len(), &roots[0]["reply_count"], &roots[0]["participants"], &roots[0]["author"]), (1, &json!(1), &json!(["ada"]), &json!("ben")));
}

#[test]
fn the_keeper_of_the_item_decides_who_reads_writes_and_removes() {
    let w = World::new();
    let bens = w.say("ben", "p1", "Lovely");
    let adas = w.say("ada", "p1", "Mine");
    assert_eq!(w.why("cy", "comments.add", json!({"on": on("p1"), "body": "Hi"})), "comments.read_only");
    assert_eq!(w.why("cy", "comments.remove", json!({"id": bens})), "comments.read_only");
    assert_eq!(w.why("ben", "comments.remove", json!({"id": adas})), "comments.not_yours");
    let can = |n: &str| w.ok(n, "comments.list", json!({"on": on("p1")}))["comments"].as_array().unwrap().iter().map(|c| c["can_remove"] == true).collect::<Vec<_>>();
    assert_eq!((can("ada"), can("ben"), can("cy")), (vec![true, true], vec![true, false], vec![false, false]));
    w.ok("ada", "comments.remove", json!({"id": bens}));
    assert_eq!(w.read("cy", json!({"on": on("p1")})), ["Mine"]);
}

/// Someone who cannot see the picture gets the same answer as for a picture, or a comment, that does not exist.
#[test]
fn a_stranger_learns_nothing() {
    let w = World::new();
    let id = w.say("ada", "p1", "Secret");
    for (op, i) in [("comments.list", json!({"on": on("p1")})), ("comments.counts", json!({"on": on("p1")})), ("comments.add", json!({"on": on("p1"), "body": "x"}))] {
        assert_eq!(w.why("eve", op, i), "NotFound", "{op}");
    }
    let (there, not) = (w.call("eve", "comments.remove", json!({"id": id})).unwrap_err(), w.call("eve", "comments.remove", json!({"id": "nothing"})).unwrap_err());
    assert_eq!((there.category, there.message), (not.category, not.message));
}

#[test]
fn it_runs_alone_and_an_item_nobody_keeps_has_no_comments() {
    assert_eq!(World::with(false).why("ada", "comments.add", json!({"on": on("p1"), "body": "x"})), "NotFound");
    assert_eq!(World::new().why("ada", "comments.add", json!({"on": {"type": "songs.song", "id": "1"}, "body": "x"})), "NotFound");
    assert_eq!(World::new().why("ada", "comments.list", json!({"on": {"type": "pictures.picture:p1", "id": "1"}})), "Invalid");
}

#[test]
fn an_answer_goes_to_a_comment_of_the_same_place_and_not_to_an_answer() {
    let w = World::new();
    let c = w.ok("ada", "comments.add", json!({"on": on("p1"), "place": "corner", "body": "Look"}))["id"].clone();
    let r = w.ok("ben", "comments.add", json!({"on": on("p1"), "place": "corner", "body": "I see", "parent": c}))["id"].clone();
    for i in [json!({"on": on("p1"), "place": "corner", "parent": r}), json!({"on": on("p1"), "parent": c}), json!({"on": on("p2"), "place": "corner", "parent": c})] {
        let mut i = i;
        i["body"] = json!("no");
        assert_eq!(w.why("ada", "comments.add", i.clone()), "comments.bad_parent", "{i}");
    }
    w.say("ada", "p1", "The whole picture");
    assert_eq!(w.ok("cy", "comments.counts", json!({"on": on("p1")}))["counts"], json!({"corner": 1}));
    assert_eq!(w.read("cy", json!({"on": on("p1"), "place": "corner"})), ["Look", "I see"]);
    // the answer goes, the count follows; the comment goes, its answers with it
    w.ok("ben", "comments.add", json!({"on": on("p1"), "place": "corner", "body": "Again", "parent": c}));
    w.ok("ben", "comments.remove", json!({"id": r}));
    assert_eq!(w.ok("ada", "comments.list", json!({"on": on("p1"), "place": "corner"}))["comments"][0]["reply_count"], 1);
    w.ok("ada", "comments.remove", json!({"id": c}));
    assert_eq!(w.read("ada", json!({"on": on("p1")})), ["The whole picture"]);
}

/// Many comments of one moment come once each, oldest first and newest first.
#[test]
fn a_long_list_comes_in_pages_and_misses_none() {
    let w = World::new();
    let made: Vec<Value> = (0..23).map(|n| json!({"id": format!("c{n:02}"), "on": on("p1"), "body": format!("{n}"), "author": "ada", "at": 1000 + n / 7, "audience": Audience::subject("ada")})).collect();
    w.0.call_as(&Identity::new("m", "m", &["mover"]), "comments.import", json!({"comments": made}), None).unwrap();
    let ids = |v: &Value| v["comments"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let (mut old, mut ask) = (vec![], json!({"on": on("p1"), "limit": 5}));
    loop {
        let got = w.ok("ada", "comments.list", ask.clone());
        old.extend(ids(&got));
        if got["next"].is_null() {
            break;
        }
        ask["after"] = got["next"].clone();
    }
    assert_eq!(old, (0..23).map(|n| format!("c{n:02}")).collect::<Vec<_>>());
    let (mut new, mut ask) = (vec![], json!({"on": on("p1"), "limit": 5, "newest": true}));
    loop {
        let got = w.ok("ada", "comments.list", ask.clone());
        let Some(last) = got["comments"].as_array().unwrap().last() else { break };
        ask["before"] = last["at"].clone();
        ask["tie"] = last["id"].clone();
        new.extend(ids(&got));
    }
    assert_eq!((new.len(), new[0].as_str()), (23, "c21"));
    new.sort();
    assert_eq!(new, old);
}

/// A picture that is thrown away takes its comments along. One that only leaves the index (put in an archive) keeps them, and no plugin
/// can speak for the items of another.
#[test]
fn comments_go_only_when_their_item_is_removed_by_its_keeper() {
    let w = World::new();
    for p in ["p1", "p2", "p3"] {
        w.say("ada", p, "Hello");
    }
    let gone = |kind: &str, id: &str| json!({"kind": kind, "id": id, "removed": true});
    w.ok("ada", "pictures.tell", json!({"kind": "pictures.updated", "data": {"entity": gone("pictures.picture", "p1")}}));
    w.ok("ada", "pictures.tell", json!({"kind": "pictures.removed", "data": {"entity": gone("songs.song", "p1"), "entities": [gone("pictures.picture", "p2")]}}));
    w.settle();
    assert_eq!([1, 2, 3].map(|n| w.read("ada", json!({"on": on(&format!("p{n}"))})).len()), [1, 0, 1]);
}

#[test]
fn only_who_may_import_writes_in_another_name_and_twice_is_once() {
    let w = World::new();
    let old = json!({"comments": [
        {"id": "b", "on": on("p1"), "body": "Yes", "author": "ben", "at": 6, "parent": "a", "audience": Audience::subject("ada")},
        {"id": "a", "on": on("p1"), "body": "Is it you?", "author": "ada", "author_display": "Ada", "at": 5, "reply_count": 1, "last_reply_at": 6, "participants": ["ben"], "audience": Audience::subject("ada")}]});
    assert_eq!(w.why("ada", "comments.import", old.clone()), "Denied");
    let mover = Identity::new("m", "m", &["mover"]);
    let go = || w.0.call_as(&mover, "comments.import", old.clone(), None).unwrap().output["imported"].clone();
    assert_eq!((go(), go()), (json!(2), json!(0)));
    let c = &w.ok("cy", "comments.list", json!({"on": on("p1"), "roots": true}))["comments"][0];
    assert_eq!((&c["id"], &c["author"], &c["at"], &c["reply_count"], &c["participants"]), (&json!("a"), &json!("ada"), &json!(5), &json!(1), &json!(["ben"])));
}

/// What the item's keeper adds to the news of a comment never stands in for the comment itself.
#[test]
fn the_news_of_a_comment_carries_the_item_and_the_words() {
    let w = World::new();
    let start = w.0.pulse_now().unwrap();
    let id = w.say("ben", "p1", "Lovely");
    let hears = |n: &str| w.0.pulse(&who(n), Some(&start), 50).unwrap().events;
    assert!(hears("eve").is_empty());
    let got = hears("cy");
    let e = serde_json::to_value(&got[0]).unwrap();
    let d = &e["data"];
    assert_eq!((&e["kind"], &d["album"], &d["text"], &d["comment"]["id"], &d["on"]), (&json!("comments.added"), &json!("summer"), &json!("Lovely"), &json!(id), &on("p1")));
}

#[test]
fn an_empty_or_endless_comment_is_refused() {
    let w = World::new();
    for body in [json!("  "), json!("x".repeat(5001)), json!({"type": "nonsense"})] {
        assert_eq!(w.why("ada", "comments.add", json!({"on": on("p1"), "body": body})), "Invalid");
    }
}

/// Many items at once, as an export asks: pages that fit the limit, in order, and nothing of an item that is closed or not there.
#[test]
fn the_comments_of_several_items_come_in_pages_and_only_from_open_ones() {
    let w = World::new();
    for (pic, n) in [("p1", 3), ("p2", 1), ("p3", 2)] {
        (0..n).for_each(|k| drop(w.say("ben", pic, &format!("{pic} {k}"))));
    }
    let items = json!([on("p1"), on("closed"), {"type": "songs.song", "id": "p1"}, on("p2"), on("p4"), on("p3")]);
    for limit in 1..=7 {
        let (mut got, mut after) = (vec![], Value::Null);
        loop {
            let mut ask = json!({"on": items, "limit": limit});
            if after.is_string() {
                ask["after"] = after;
            }
            let page = w.ok("cy", "comments.each", ask);
            let page_of = page["comments"].as_array().unwrap();
            assert!(page_of.len() <= limit && page["known"] == true);
            got.extend(page_of.iter().map(|c| c["body"].as_str().unwrap().to_string()));
            after = page["next"].clone();
            if after.is_null() {
                break;
            }
        }
        assert_eq!(got, ["p1 0", "p1 1", "p1 2", "p2 0", "p3 0", "p3 1"], "{limit} at a time");
    }
    assert_eq!(w.ok("eve", "comments.each", json!({"on": items})), json!({"comments": [], "known": false, "next": null}));
    assert_eq!(w.why("cy", "comments.each", json!({"on": items, "after": "x"})), "Invalid");
}
