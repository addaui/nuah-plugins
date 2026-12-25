// SPDX-License-Identifier: Apache-2.0
//! Comments and changes of a file together, in a product that has files and nothing else this plugin could know.
use nuah_activity::Activity;
use nuah_adapters::*;
use nuah_comments::Comments;
use nuah_history::History;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

/// Files in folders. `ada` looks after them, `ben` reads and comments, nobody else knows of them. It has something of its own to tell too.
struct Files;
impl Plugin for Files {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/files", "version": "1", "namespaces": ["files"], "scopes": ["files.friends"],
            "requires": {"capabilities": ["emit"]},
            "provides": [{"extension_point": "access.item", "optional": true, "data": {"types": ["files.file", "files.folder"]}}, {"extension_point": "comments.item", "optional": true}, {"extension_point": "history.item", "optional": true}, {"extension_point": "activity.source", "optional": true},
                {"extension_point": "history.event", "optional": true, "data": {"events": [
                    {"kind": "files.changed", "on": {"type": "files.file", "path": "file"}, "in": {"type": "files.folder", "path": "folder"}},
                    {"kind": "comments.added", "on": {"path": "on"}, "in": {"type": "files.folder", "path": "folder"}, "elsewhere": true}]}}],
            "events": {"files.changed": {}},
            "operations": {"files.tell": {"kind": "command", "input": {"type": "object"}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.scope("files.friends", |_, _, who| Ok(["ada", "ben"].contains(&who)));
        b.provide("history.event", |_, _| Ok(json!({})));
        b.provide("history.item", |tx, i| Ok(if i["on"]["type"] == "files.folder" && tx.who().subject == "ada" { json!({}) } else { Value::Null }));
        b.provide("comments.item", |_, i| {
            Ok(if i["on"]["type"] == "files.file" { json!({"audience": Audience::scope("files.friends", "all"), "about": {"folder": "docs"}}) } else { Value::Null })
        });
        b.provide("access.item", |tx, i| {
            let (items, friend) = (i["items"].as_array().unwrap(), ["ada", "ben"].contains(&tx.who().subject.as_str()));
            let may = if friend { json!({"can": ["see", "change"]}) } else { Value::Null };
            Ok(if items[0]["type"].as_str().unwrap().starts_with("files.") { json!({"items": vec![may; items.len()]}) } else { Value::Null })
        });
        b.provide("activity.source", |_, i| {
            if i["on"]["id"] == "broken" {
                return Err(Error::internal("no disk"));
            }
            Ok(if i["on"]["id"] == "scanned" { json!({"items": [{"at": 5, "source": "scan", "kind": "clean", "id": "s"}]}) } else { Value::Null })
        });
        b.op("files.tell", |tx, i| {
            tx.emit("files.changed", Audience::subject("ada"), i)?;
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
    fn with(off: &[&str]) -> World {
        let clock = FixedClock::at(1_800_000_000_000);
        let catalog = Catalog(vec![Arc::new(AdapterMemory), Arc::new(EverybodyPlugin), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(nuah_access::Access), Arc::new(Comments), Arc::new(History), Arc::new(Activity), Arc::new(Files)]);
        let mut p = Profile { name: "t".into(), enabled: catalog.0.iter().map(|p| p.manifest().id).filter(|x| !off.contains(&x.as_str())).collect(), ..Default::default() };
        let on = |x: &str| !off.contains(&x);
        if on("@nuah/comments") {
            p.grants.insert("@nuah/comments".into(), vec!["emit".into(), "call:@nuah/access:access.may".into(), "event:@test/files:files.changed".into()]);
        }
        if on("@nuah/history") {
            let mut hears = vec!["call:@nuah/access:access.may".to_string(), "event:@test/files:files.changed".to_string()];
            hears.extend(on("@nuah/comments").then(|| "event:@nuah/comments:comments.added".to_string()));
            p.grants.insert("@nuah/history".into(), hears);
        }
        p.grants.insert("@test/files".into(), vec!["emit".into()]);
        World(Core::start(&Distribution { name: "t".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>())), clock)
    }
    fn call(&self, w: &str, op: &str, i: Value) -> Result<Value> {
        self.0.call_as(&who(w), op, i, None).map(|r| r.output)
    }
    fn change(&self, id: &str, folder: &str, to: &str) {
        self.call("ada", "files.tell", json!({"file": id, "folder": folder, "to": to})).unwrap();
        while self.0.drain_listeners().unwrap() > 0 {}
    }
    fn say(&self, w: &str, id: &str, body: &str) -> String {
        let c = self.call(w, "comments.add", json!({"on": file(id), "body": body})).unwrap();
        while self.0.drain_listeners().unwrap() > 0 {}
        c["id"].as_str().unwrap().into()
    }
    fn feed(&self, w: &str, id: &str) -> Vec<String> {
        let got = self.call(w, "activity.feed", json!({"on": file(id)})).unwrap();
        got["items"].as_array().unwrap().iter().map(|x| format!("{} {}", x["source"].as_str().unwrap(), x["body"].as_str().or(x["data"]["to"].as_str()).unwrap_or("-"))).collect()
    }
}
fn file(id: &str) -> Value {
    json!({"type": "files.file", "id": id})
}

#[test]
fn comments_and_changes_of_a_file_come_together_newest_first() {
    let w = World::with(&[]);
    w.change("a", "docs", "v1");
    w.1.advance(1000);
    w.say("ben", "a", "Nice");
    w.1.advance(1000);
    w.change("a", "docs", "v2");
    w.change("b", "docs", "another file");
    assert_eq!(w.feed("ada", "a"), ["history v2", "comments Nice", "history v1"], "and a comment is told once, by who keeps it");
}

#[test]
fn everyone_gets_what_they_may_see_and_a_stranger_learns_nothing() {
    let w = World::with(&[]);
    w.change("a", "docs", "v1");
    w.say("ada", "a", "Hello");
    assert_eq!(w.feed("ben", "a"), ["comments Hello"], "ben may not read the history");
    for (person, on) in [("eve", file("a")), ("ada", json!({"type": "songs.song", "id": "s"}))] {
        assert_eq!(w.call(person, "activity.feed", json!({"on": on})).unwrap_err().category, Category::NotFound);
    }
}

#[test]
fn it_works_with_either_of_them_alone_and_they_work_without_it() {
    let w = World::with(&["@nuah/comments"]);
    w.change("a", "docs", "v1");
    assert_eq!(w.feed("ada", "a"), ["history v1"]);
    let w = World::with(&["@nuah/history"]);
    w.say("ada", "a", "Hi");
    assert_eq!(w.feed("ada", "a"), ["comments Hi"]);
    let w = World::with(&["@nuah/activity"]);
    w.say("ada", "a", "Hi");
    w.change("a", "docs", "v1");
    assert_eq!(w.call("ada", "comments.list", json!({"on": file("a")})).unwrap()["comments"].as_array().unwrap().len(), 1);
}

/// What it belongs to is where it was last; who looks after another folder does not read along, and neither does one who only says so.
#[test]
fn an_item_is_read_through_what_it_belongs_to() {
    let w = World::with(&[]);
    w.change("a", "docs", "v1");
    w.1.advance(1000);
    w.change("a", "other", "v2");
    assert_eq!(w.feed("ada", "a"), ["history v2"]);
    let within = |folder: &str| w.call("ada", "activity.feed", json!({"on": file("a"), "in": {"type": "files.folder", "id": folder}})).unwrap()["items"][0]["data"]["to"].clone();
    assert_eq!((within("docs"), within("other")), (json!("v1"), json!("v2")));
}

#[test]
fn another_plugin_adds_lines_and_one_that_fails_does_not_hide_the_rest() {
    let w = World::with(&[]);
    w.say("ada", "scanned", "Look");
    assert_eq!(w.feed("ada", "scanned"), ["comments Look", "scan -"]);
    w.say("ada", "broken", "Still here");
    let got = w.call("ada", "activity.feed", json!({"on": file("broken")})).unwrap();
    assert_eq!((got["items"].as_array().unwrap().len(), &got["incomplete"]), (1, &json!(true)));
}

/// Comments and changes, many of one moment: each comes once, whatever a page holds.
#[test]
fn pages_miss_none_and_repeat_none() {
    let w = World::with(&[]);
    for n in 0..24 {
        if n % 2 == 0 { w.say("ada", "a", &format!("c{n}")); } else { w.change("a", "docs", &format!("v{n}")); }
        if n % 6 == 5 { w.1.advance(1000); }
    }
    for limit in [1, 3, 5, 100] {
        let (mut seen, mut times, mut ask) = (vec![], vec![], json!({"on": file("a"), "limit": limit}));
        loop {
            let got = w.call("ada", "activity.feed", ask.clone()).unwrap();
            for x in got["items"].as_array().unwrap() {
                seen.push(x["id"].as_str().unwrap().to_string());
                times.push(x["at"].as_i64().unwrap());
            }
            if got["next"].is_null() {
                break;
            }
            ask["before"] = got["next"].clone();
        }
        assert!(times.windows(2).all(|t| t[0] >= t[1]), "{limit}: newest first");
        seen.sort();
        seen.dedup();
        assert_eq!((seen.len(), times.len()), (24, 24), "{limit} at a time");
    }
    assert_eq!(w.call("ada", "activity.feed", json!({"on": file("a"), "before": "x"})).unwrap_err().category, Category::Invalid);
}
