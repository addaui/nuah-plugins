// SPDX-License-Identifier: Apache-2.0
//! The history of settings and pictures, kept by a plugin that knows neither: it is told which events count, and who may read is asked.
use nuah_adapters::*;
use nuah_history::History;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

/// Albums with pictures in them, and settings that stand alone. `ada` looks after all of it.
struct House;
impl Plugin for House {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/house", "version": "1", "namespaces": ["house"],
            "requires": {"capabilities": ["emit"], "extension_points": ["history.item@^1", "access.item@^1"]},
            "provides": [{"extension_point": "history.item"}, {"extension_point": "access.item", "data": {"types": ["house.album", "house.picture", "house.setting"]}}, {"extension_point": "history.event", "data": {"events": [
                {"kind": "house.picture_changed", "on": {"type": "house.picture", "path": "picture.id"}, "in": {"type": "house.album", "path": "album"}},
                {"kind": "house.drawn", "on": {"path": "on"}, "in": {"type": "house.album", "path": "album"}, "merge": 10},
                {"kind": "house.setting_changed", "on": {"type": "house.setting", "path": "setting"}},
                {"kind": "house.album_removed", "on": {"type": "house.album", "path": "album"}, "forget": true},
                {"kind": "house.framed", "on": {"type": "house.picture", "path": "picture"}, "in": {"type": "house.album", "path": "album"}, "keep": ["version"]},
                {"kind": "house.hung", "on": {"type": "house.picture", "path": "picture"}, "in": {"type": "house.album", "path": "album"}, "keep": []},
                {"kind": "house.burnt", "on": {"type": "house.picture", "path": "picture"}, "forget": true, "also": {"type": "house.picture", "path": "copies"}}]}}],
            "events": {"house.picture_changed": {}, "house.drawn": {}, "house.setting_changed": {}, "house.album_removed": {}, "house.whispered": {}, "house.framed": {}, "house.hung": {}, "house.burnt": {}},
            "operations": {"house.tell": {"kind": "command", "input": {"type": "object"}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("history.event", |_, _| Ok(json!({})));
        // `cy` sees it all and still may not read what happened; for `dan`, who sees nothing, it says yes where it should not
        b.provide("history.item", |tx, i| Ok(if i["on"]["type"].as_str().unwrap().starts_with("house.") && ["ada", "dan"].contains(&tx.who().subject.as_str()) { json!({}) } else { Value::Null }));
        b.provide("access.item", |tx, i| {
            let items = i["items"].as_array().unwrap();
            let may = if ["ada", "cy"].contains(&tx.who().subject.as_str()) { json!({"can": ["see"]}) } else { Value::Null };
            Ok(if items[0]["type"].as_str().unwrap().starts_with("house.") { json!({"items": vec![may; items.len()]}) } else { Value::Null })
        });
        b.op("house.tell", |tx, i| {
            tx.emit(i["kind"].as_str().unwrap(), Audience::subject("ada"), i["data"].clone())?;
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
        let clock = FixedClock::at(1_800_000_000_000);
        let catalog = Catalog(vec![Arc::new(AdapterMemory), Arc::new(EverybodyPlugin), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(nuah_access::Access), Arc::new(History), Arc::new(House)]);
        let mut p = Profile { name: "t".into(), enabled: catalog.0.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
        p.grants.insert("@nuah/history".into(), ["picture_changed", "drawn", "setting_changed", "album_removed", "whispered", "framed", "hung", "burnt"].map(|e| format!("event:@test/house:house.{e}")).into_iter().chain(["call:@nuah/access:access.may".into()]).collect());
        p.grants.insert("@test/house".into(), vec!["emit".into()]);
        p.permissions.insert("history.import".into(), vec!["mover".into()]);
        World(Core::start(&Distribution { name: "t".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>())), clock)
    }
    fn call(&self, w: &str, op: &str, i: Value) -> Result<Value> {
        self.0.call_as(&who(w), op, i, None).map(|r| r.output)
    }
    /// Something happens, a second later than what was before it.
    fn tell(&self, w: &str, kind: &str, data: Value) {
        self.1.advance(1000);
        self.call(w, "house.tell", json!({"kind": kind, "data": data})).unwrap();
        while self.0.drain_listeners().unwrap() > 0 {}
    }
    fn picture(&self, w: &str, album: &str, id: &str, title: &str) {
        self.tell(w, "house.picture_changed", json!({"album": album, "picture": {"id": id}, "title": title}));
    }
    fn list(&self, i: Value) -> Vec<Value> {
        self.call("ada", "history.list", i).unwrap()["entries"].as_array().unwrap().clone()
    }
    fn titles(&self, i: Value) -> Vec<String> {
        self.list(i).iter().map(|e| e["data"]["title"].as_str().unwrap_or("-").to_string()).collect()
    }
}
fn album(id: &str) -> Value {
    json!({"type": "house.album", "id": id})
}

#[test]
fn it_answers_who_changed_this_setting() {
    let w = World::new();
    w.tell("ben", "house.setting_changed", json!({"setting": "door", "to": "open"}));
    w.tell("cy", "house.setting_changed", json!({"setting": "lamp", "to": "on"}));
    let got = w.list(json!({"in": {"type": "house.setting", "id": "door"}}));
    assert_eq!((got.len(), &got[0]["actor"], &got[0]["data"]["to"], &got[0]["on"]["id"]), (1, &json!("ben"), &json!("open"), &json!("door")));
}

#[test]
fn a_whole_is_read_with_everything_in_it_and_one_of_them_alone() {
    let w = World::new();
    w.picture("ben", "a1", "p1", "Sea");
    w.picture("ada", "a1", "p2", "Hill");
    w.picture("ada", "a2", "p1", "Elsewhere");
    assert_eq!(w.titles(json!({"in": album("a1")})), ["Hill", "Sea"]);
    assert_eq!(w.titles(json!({"in": album("a1"), "on": {"type": "house.picture", "id": "p1"}})), ["Sea"]);
}

/// Who may not read learns the same as about something that does not exist, also when asking for a part through a whole of its own.
#[test]
fn only_whom_the_keeper_lets_reads() {
    let w = World::new();
    w.picture("ben", "a1", "p1", "Sea");
    for i in [json!({"in": album("a1")}), json!({"in": {"type": "house.picture", "id": "p1"}}), json!({"in": {"type": "songs.song", "id": "s"}})] {
        // ben may neither; cy sees it, and its history is more than that; nobody is let in by the second question alone
        for who in ["ben", "cy", "dan"] {
            let e = w.call(who, "history.list", i.clone()).unwrap_err();
            assert_eq!((e.category, e.message.as_str()), (Category::NotFound, "item not found"), "{who}");
        }
    }
    assert_eq!(w.call("ada", "history.list", json!({"in": {"type": "songs.song", "id": "s"}})).unwrap_err().category, Category::NotFound, "nobody keeps it");
    assert_eq!(w.call("ada", "history.list", json!({"in": {"type": "house.album:a1", "id": "s"}})).unwrap_err().category, Category::Invalid);
    assert!(w.titles(json!({"in": {"type": "house.picture", "id": "p1"}})).is_empty(), "a part is read through its whole");
}

#[test]
fn what_nobody_declared_or_is_part_of_something_else_is_not_kept() {
    let w = World::new();
    w.tell("ada", "house.whispered", json!({"album": "a1"}));
    w.tell("ada", "house.picture_changed", json!({"album": "a1", "picture": {"id": "p1"}, "cascade": true}));
    w.tell("ada", "house.picture_changed", json!({"album": null, "picture": {"id": "p1"}}));
    w.tell("ada", "house.picture_changed", json!({"album": "a1"}));
    assert!(w.list(json!({"in": album("a1")})).is_empty());
}

#[test]
fn much_work_on_one_item_is_one_entry_per_person_and_ten_minutes() {
    let w = World::new();
    let draw = |who: &str, id: &str, what: &str| w.tell(who, "house.drawn", json!({"album": "a1", "on": {"type": "house.sketch", "id": id}, "changes": {what: true}}));
    draw("ada", "s1", "line");
    draw("ada", "s1", "dot");
    draw("ben", "s1", "line");
    draw("ada", "s2", "line");
    assert_eq!(w.list(json!({"in": album("a1")})).len(), 3);
    let mine = w.list(json!({"in": album("a1"), "on": {"type": "house.sketch", "id": "s1"}})).into_iter().find(|e| e["actor"] == "ada").unwrap();
    assert_eq!(mine["data"]["changes"], json!({"line": true, "dot": true}));
    w.1.advance(600_000);
    draw("ada", "s1", "dot");
    assert_eq!(w.list(json!({"in": album("a1")})).len(), 4);
}

#[test]
fn what_is_removed_for_good_takes_its_history_along() {
    let w = World::new();
    for n in 0..250 {
        w.picture("ada", "a1", &format!("p{n}"), "x");
    }
    w.picture("ada", "a2", "p1", "stays");
    w.tell("ada", "house.album_removed", json!({"album": "a1"}));
    assert_eq!((w.list(json!({"in": album("a1")})).len(), w.titles(json!({"in": album("a2")}))), (0, vec!["stays".to_string()]));
}

/// Many entries of one moment, some of a kind that is left out: every other one comes once, whatever the page holds.
#[test]
fn pages_miss_none_and_repeat_none() {
    let w = World::new();
    let made: Vec<Value> = (0..40).map(|n| json!({"id": format!("e{n:02}"), "in": album("a1"), "on": album("a1"), "kind": if n % 4 == 0 { "noise.made" } else { "house.x" }, "actor": "ada", "at": 1000 + n / 9})).collect();
    let mover = Identity::new("m", "m", &["mover"]);
    let import = || w.0.call_as(&mover, "history.import", json!({"entries": made}), None).unwrap().output["imported"].clone();
    assert_eq!((import(), import()), (json!(40), json!(0)));
    assert_eq!(w.call("ada", "history.import", json!({"entries": []})).unwrap_err().category, Category::Denied);
    let mut want: Vec<String> = (0..40).filter(|n| n % 4 != 0).map(|n| format!("e{n:02}")).collect();
    for limit in [1, 4, 7, 100] {
        let (mut seen, mut ask) = (vec![], json!({"in": album("a1"), "without": ["noise.*"], "limit": limit}));
        loop {
            let got = w.call("ada", "history.list", ask.clone()).unwrap();
            seen.extend(got["entries"].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap().to_string()));
            if got["next"].is_null() {
                break;
            }
            ask["before"] = got["next"].clone();
        }
        assert_eq!(&seen[0], "e37", "newest first");
        seen.sort();
        want.sort();
        assert_eq!(seen, want, "{limit} at a time");
    }
    assert_eq!(w.list(json!({"in": album("a1"), "skip": 38})).len(), 2);
}

#[test]
fn only_the_fields_named_are_kept() {
    let w = World::new();
    w.tell("ada", "house.framed", json!({"album": "a1", "picture": "p1", "version": 2, "title": "Secret"}));
    w.tell("ada", "house.hung", json!({"album": "a1", "picture": "p1", "title": "Secret"}));
    assert_eq!(w.list(json!({"in": album("a1")})).iter().map(|e| e["data"].clone()).collect::<Vec<_>>(), [json!({}), json!({"version": 2})]);
}

#[test]
fn what_belonged_to_a_removed_item_is_forgotten_with_it() {
    let w = World::new();
    for p in ["p1", "p2", "p3", "p4"] {
        w.tell("ada", "house.hung", json!({"album": "a1", "picture": p}));
    }
    w.tell("ada", "house.burnt", json!({"picture": "p1", "copies": ["p2", "p3"]}));
    assert_eq!(w.list(json!({"in": album("a1")})).iter().map(|e| e["on"]["id"].clone()).collect::<Vec<_>>(), ["p4"]);
}
