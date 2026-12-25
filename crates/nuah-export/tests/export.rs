// SPDX-License-Identifier: Apache-2.0
//! A folder of files, taken out as one document, in a product that has files and nothing else this plugin could know.
use nuah_adapters::*;
use nuah_comments::Comments;
use nuah_export::Export;
use nuah_history::History;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

const FILES: usize = 7;

/// Folders with files in them. `ada` looks after them, `ben` reads and comments, nobody else knows of them.
struct Files;
impl Plugin for Files {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/files", "version": "1", "namespaces": ["files"], "scopes": ["files.friends"],
            "requires": {"capabilities": ["emit"]},
            "provides": [{"extension_point": "access.item", "data": {"types": ["files.file", "files.folder"]}}, {"extension_point": "comments.item", "optional": true}, {"extension_point": "exports.allow", "optional": true}, {"extension_point": "history.item", "optional": true},
                {"extension_point": "exports.part", "optional": true, "data": {"parts": ["files", "files.tags"]}},
                {"extension_point": "history.event", "optional": true, "data": {"events": [{"kind": "files.changed", "on": {"type": "files.file", "path": "file"}, "in": {"type": "files.folder", "path": "folder"}}]}}],
            "events": {"files.changed": {}},
            "operations": {"files.tell": {"kind": "command", "input": {"type": "object"}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.scope("files.friends", |_, _, who| Ok(friend(who)));
        b.provide("history.event", |_, _| Ok(json!({})));
        b.provide("history.item", |tx, i| Ok(if i["on"]["type"] == "files.folder" && tx.who().subject == "ada" { json!({}) } else { Value::Null }));
        b.provide("exports.allow", |_, i| Ok(if i["on"]["id"] == "sealed" { json!({"reject": "files.sealed"}) } else { json!({"pass": true}) }));
        b.provide("comments.item", |_, i| {
            Ok(if i["on"]["type"] == "files.file" { json!({"audience": Audience::scope("files.friends", "all")}) } else { Value::Null })
        });
        // one folder holds a file only ada sees, and one a file nobody can say anything of
        b.provide("access.item", |tx, i| {
            let (items, who) = (i["items"].as_array().unwrap(), tx.who().subject.clone());
            if !items[0]["type"].as_str().unwrap().starts_with("files.") {
                return Ok(Value::Null);
            }
            if items.iter().any(|x| x["id"] == "unsure") {
                return Err(Error::internal("no disk"));
            }
            Ok(json!({"items": items.iter().map(|x| if friend(&who) && (x["id"] != "hers" || who == "ada") { json!({"can": ["see", "change"]}) } else { Value::Null }).collect::<Vec<_>>()}))
        });
        // three files at a time, then the tags
        b.provide("exports.part", |tx, i| {
            if i["on"][0]["type"] != "files.folder" || !friend(&tx.who().subject) || i["of"].as_str().is_some_and(|p| p != "@test/files") {
                return Ok(Value::Null);
            }
            if i["on"][0]["id"] == "shelf" {
                return Ok(json!({"name": "files", "holds": "files.folder", "items": [{"id": "docs"}]}));
            }
            if let Some(more) = ["hers", "unsure"].into_iter().find(|n| i["on"][0]["id"] == format!("with {n}")) {
                return Ok(json!({"name": "files", "holds": "files.file", "items": [{"id": "f1"}, {"id": more}]}));
            }
            if i["after"] == "tags" {
                return Ok(json!({"name": "files.tags", "items": [{"name": "red"}]}));
            }
            let from: usize = i["after"].as_str().unwrap_or("0").parse().unwrap();
            let to = (from + 3).min(FILES);
            let next = if to < FILES { to.to_string() } else { "tags".into() };
            Ok(json!({"name": "files", "holds": "files.file", "items": (from..to).map(|n| json!({"id": format!("f{n}")})).collect::<Vec<_>>(), "next": next}))
        });
        b.op("files.tell", |tx, i| {
            tx.emit("files.changed", Audience::subject("ada"), i)?;
            Ok(json!({}))
        });
    }
}
/// Things nobody else knows, which everybody may see.
struct Things;
impl Plugin for Things {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/things", "version": "1", "namespaces": ["any"], "provides": [{"extension_point": "access.item", "data": {"types": ["any.thing"]}}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("access.item", |_, i| {
            let items = i["items"].as_array().unwrap();
            Ok(if items[0]["type"] == "any.thing" { json!({"items": vec![json!({"can": ["see"]}); items.len()]}) } else { Value::Null })
        });
    }
}
fn friend(who: &str) -> bool {
    ["ada", "ben"].contains(&who)
}

/// A plugin nobody planned for. What it does depends on the item it is asked about.
struct Scan(&'static str);
impl Plugin for Scan {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": self.0, "version": "1", "namespaces": [self.0.rsplit('/').next().unwrap()], "provides": [{"extension_point": "exports.part", "optional": true, "data": {"parts": ["scan"]}}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let me = self.0;
        b.provide("exports.part", move |tx, i| {
            if !friend(&tx.who().subject) || i["of"].as_str().is_some_and(|p| p != me) {
                return Ok(Value::Null);
            }
            let asked = |id: &str| i["on"].as_array().unwrap().iter().any(|on| on["id"] == id);
            if let Some(on) = i["on"].as_array().unwrap().iter().find(|on| on["id"] == "clean" || on["id"] == "f3") {
                return Ok(json!({"name": "scan", "items": [{"by": me, "on": on, "in": i["in"]}]}));
            }
            match i["after"].is_string() {
                _ if asked("broken") => Err(Error::internal("no disk")),
                true if asked("half") => Err(Error::internal("no disk")),
                false if asked("half") => Ok(json!({"name": "scan", "items": [1], "next": "2"})),
                _ if asked("endless") => Ok(json!({"name": "scan", "items": [1], "next": "again"})),
                _ if asked("astray") => Ok(json!({"name": "files", "items": [1]})),
                _ => Ok(Value::Null),
            }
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
    /// With these besides the export itself, and at most so many bytes in one.
    fn with(on: Vec<Arc<dyn Plugin>>, max: Option<u64>) -> World {
        World::of(on.into_iter().chain([Arc::new(Export) as Arc<dyn Plugin>]).collect(), max)
    }
    fn of(on: Vec<Arc<dyn Plugin>>, max: Option<u64>) -> World {
        let clock = FixedClock::at(1_800_000_000_000);
        let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(EverybodyPlugin), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(nuah_access::Access)];
        all.extend(on);
        let catalog = Catalog(all);
        let ids: Vec<String> = catalog.0.iter().map(|p| p.manifest().id).collect();
        let on = |x: &str| ids.iter().any(|id| id == x);
        let mut p = Profile { name: "t".into(), enabled: ids.clone(), ..Default::default() };
        if on("@nuah/comments") {
            p.grants.insert("@nuah/comments".into(), vec!["emit".into(), "call:@nuah/access:access.may".into(), "event:@test/files:files.changed".into()]);
        }
        if on("@nuah/history") {
            p.grants.insert("@nuah/history".into(), vec!["call:@nuah/access:access.may".into(), "event:@test/files:files.changed".into()]);
        }
        if on("@nuah/export") {
            p.grants.insert("@nuah/export".into(), vec!["call:@nuah/access:access.may".into()]);
        }
        if on("@test/files") {
            p.grants.insert("@test/files".into(), vec!["emit".into()]);
        }
        if let Some(max) = max {
            p.settings.insert("@nuah/export".into(), json!({"max_bytes": max}));
        }
        World(Core::start(&Distribution { name: "t".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>())), clock)
    }
    fn whole(max: Option<u64>) -> World {
        World::with(vec![Arc::new(Files), Arc::new(Comments), Arc::new(History)], max)
    }
    fn call(&self, w: &str, op: &str, i: Value) -> Result<Value> {
        self.0.call_as(&who(w), op, i, None).map(|r| r.output)
    }
    fn make(&self, w: &str, kind: &str, id: &str) -> Value {
        self.call(w, "exports.make", json!({"on": {"type": kind, "id": id}})).unwrap()
    }
    fn say(&self, file: &str, body: &str) {
        self.call("ada", "comments.add", json!({"on": {"type": "files.file", "id": file}, "body": body})).unwrap();
        self.1.advance(1000);
    }
    fn change(&self, file: &str) {
        self.call("ada", "files.tell", json!({"file": file, "folder": "docs"})).unwrap();
        self.1.advance(1000);
        while self.0.drain_listeners().unwrap() > 0 {}
    }
}
fn names(x: &Value) -> Vec<&str> {
    x["parts"].as_object().unwrap().keys().map(|k| k.as_str()).collect()
}
fn count(x: &Value, part: &str) -> usize {
    x["parts"][part].as_array().unwrap().len()
}

/// Whoever may read a folder takes out what a plugin keeps about it, though nobody told the export of that plugin.
#[test]
fn what_a_plugin_keeps_is_in_the_export_by_itself() {
    let w = World::with(vec![Arc::new(Things), Arc::new(Scan("@test/scan"))], None);
    let got = w.make("ada", "any.thing", "clean");
    assert_eq!((names(&got), &got["parts"]["scan"][0]["by"], &got["incomplete"]), (vec!["scan"], &json!("@test/scan"), &json!([])));
    assert_eq!((&got["on"], &got["exported_at"]), (&json!({"type": "any.thing", "id": "clean"}), &json!(1_800_000_000_000i64)));
}

/// Someone else learns no more than that there is nothing, as for a folder that never was.
#[test]
fn a_stranger_gets_what_there_is_for_a_thing_that_never_was() {
    let w = World::whole(None);
    w.say("f1", "Hello");
    for (person, on) in [("eve", json!({"type": "files.folder", "id": "docs"})), ("eve", json!({"type": "files.file", "id": "f1"})), ("ada", json!({"type": "songs.song", "id": "s"}))] {
        assert_eq!(w.call(person, "exports.make", json!({"on": on})).unwrap_err().category, Category::NotFound);
    }
}

/// Whoever keeps an item may keep it from being taken out, though it can be read.
#[test]
fn an_item_that_is_not_to_be_exported_is_refused() {
    let w = World::whole(None);
    w.say("sealed", "Hello");
    let e = w.call("ada", "exports.make", json!({"on": {"type": "files.file", "id": "sealed"}})).unwrap_err();
    assert_eq!((e.category, e.reason.as_deref()), (Category::Conflict, Some("kernel.rejected")));
}

#[test]
fn a_part_someone_may_not_read_is_not_even_named() {
    let w = World::whole(None);
    w.change("f1");
    assert_eq!(names(&w.make("ada", "files.folder", "docs")), ["comments", "files", "files.tags", "history"]);
    let ben = w.make("ben", "files.folder", "docs");
    assert_eq!((names(&ben), &ben["incomplete"]), (vec!["comments", "files", "files.tags"], &json!([])));
    assert!(!ben.to_string().contains("history"));
}

/// The comments on the files of a folder come with the folder: neither comments nor files know of the other.
#[test]
fn what_is_kept_about_the_items_of_a_whole_comes_with_it() {
    let w = World::with(vec![Arc::new(Files), Arc::new(Comments), Arc::new(History), Arc::new(Scan("@test/scan"))], None);
    w.say("f5", "Later");
    w.say("f1", "Sooner");
    w.change("f1");
    let got = w.make("ada", "files.folder", "docs");
    let said: Vec<&str> = got["parts"]["comments"].as_array().unwrap().iter().map(|c| c["body"].as_str().unwrap()).collect();
    assert_eq!((said, count(&got, "files"), count(&got, "files.tags")), (vec!["Sooner", "Later"], FILES, 1), "in the order of the files, over three pages");
    assert_eq!(got["parts"]["comments"][0]["on"], json!({"type": "files.file", "id": "f1"}));
    assert!(got["parts"]["comments"][0].get("can_remove").is_none(), "what the reader may do is not part of what is kept");
    assert_eq!(got["parts"]["scan"], json!([{"by": "@test/scan", "on": {"type": "files.file", "id": "f3"}, "in": [{"type": "files.folder", "id": "docs"}]}]));
    assert_eq!(count(&got, "history"), 1, "the folder's history told it already");
}

/// A shelf with a folder with files: the history is of the folder, so it comes with that one, and once.
#[test]
fn a_whole_in_a_whole_brings_everything_once() {
    let w = World::whole(None);
    w.say("f1", "Hello");
    w.change("f1");
    let got = w.make("ada", "files.folder", "shelf");
    assert_eq!((count(&got, "comments"), count(&got, "history"), &got["incomplete"]), (1, 1, &json!([])));
}

#[test]
fn one_file_by_itself_brings_its_comments_and_its_history() {
    let w = World::whole(None);
    w.say("f1", "Hello");
    w.change("f1");
    w.change("f2");
    let got = w.make("ada", "files.file", "f1");
    assert_eq!((names(&got), count(&got, "comments"), count(&got, "history")), (vec!["comments", "history"], 1, 1));
    assert_eq!(names(&w.make("ben", "files.file", "f1")), ["comments"]);
}

#[test]
fn a_part_that_fails_is_named_and_the_rest_still_comes() {
    let w = World::with(vec![Arc::new(Things), Arc::new(Comments), Arc::new(Files), Arc::new(Scan("@test/scan"))], None);
    w.say("broken", "Still here");
    w.say("half", "Here too");
    for (id, scan) in [("broken", None), ("half", Some(json!([1])))] {
        let got = w.make("ada", "files.file", id);
        assert_eq!((count(&got, "comments"), &got["incomplete"], got["parts"].get("scan")), (1, &json!(["scan"]), scan.as_ref()), "{id}");
    }
    let e = w.call("ada", "exports.make", json!({"on": {"type": "any.thing", "id": "broken"}})).unwrap_err();
    assert_eq!(e.category, Category::Internal, "nothing came, and that is not to say there is nothing");
}

/// One that goes round in a circle, or gives a part it never said it has, does not get to do so.
#[test]
fn a_plugin_that_does_not_keep_to_the_point_is_named_as_missing() {
    let w = World::with(vec![Arc::new(Comments), Arc::new(Files), Arc::new(Scan("@test/scan"))], None);
    for (id, parts) in [("endless", vec!["comments", "scan"]), ("astray", vec!["comments"])] {
        let got = w.make("ada", "files.file", id);
        assert_eq!((names(&got), &got["incomplete"]), (parts, &json!(["scan"])), "{id}");
    }
}

#[test]
fn two_plugins_with_a_part_of_one_name_are_told_apart_whichever_comes_first() {
    let w = World::with(vec![Arc::new(Things), Arc::new(Scan("@test/scan")), Arc::new(Scan("@other/scan2"))], None);
    let got = w.make("ada", "any.thing", "clean");
    assert_eq!(names(&got), ["@other/scan2:scan", "@test/scan:scan"]);
    assert_eq!(got["parts"]["@test/scan:scan"][0]["by"], "@test/scan");
}

#[test]
fn more_comments_and_changes_than_one_page_holds_all_come_once() {
    let w = World::whole(None);
    for n in 0..501 {
        w.call("ada", "comments.add", json!({"on": {"type": "files.file", "id": if n < 300 { "f1" } else { "f2" }}, "body": format!("c{n}")})).unwrap();
        w.call("ada", "files.tell", json!({"file": "f1", "folder": "docs", "n": n})).unwrap();
    }
    while w.0.drain_listeners().unwrap() > 0 {}
    let got = w.make("ada", "files.folder", "docs");
    for part in ["comments", "history"] {
        let mut ids: Vec<&str> = got["parts"][part].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!((ids.len(), count(&got, part)), (501, 501), "{part}");
    }
    // a page that ends where the comments on a file do, and one that ends within them
    for more in [200, 1] {
        for n in 0..more {
            w.call("ada", "comments.add", json!({"on": {"type": "files.file", "id": "f1"}, "body": format!("d{n}")})).unwrap();
        }
        let got = w.make("ada", "files.folder", "docs");
        assert_eq!((count(&got, "comments") - 501) % 200, if more == 1 { 1 } else { 0 });
        let on: Vec<&str> = got["parts"]["comments"].as_array().unwrap().iter().map(|c| c["on"]["id"].as_str().unwrap()).collect();
        assert!(on.windows(2).all(|p| p[0] <= p[1]), "those on one file stay together");
    }
}

/// It stops between two items, says which parts are not whole, and does not name one that is.
#[test]
fn at_its_size_an_export_stops_and_says_what_is_missing() {
    let words = "x".repeat(400);
    for (max, incomplete) in [(1024, json!(["comments"])), (40, json!(["comments", "files", "files.tags"]))] {
        let w = World::with(vec![Arc::new(Files), Arc::new(Comments)], Some(max));
        for n in 0..FILES {
            w.say(&format!("f{n}"), &words);
        }
        let got = w.make("ada", "files.folder", "docs");
        assert_eq!(got["incomplete"], incomplete, "{max}");
        assert!(got["parts"].to_string().len() < max as usize + 200, "{max}: {}", got["parts"]);
    }
    let w = World::with(vec![Arc::new(Files), Arc::new(Comments)], None);
    w.say("f1", &words);
    assert_eq!(w.make("ada", "files.folder", "docs")["incomplete"], json!([]));
}

#[test]
fn the_others_work_without_it() {
    let w = World::of(vec![Arc::new(Files), Arc::new(Comments), Arc::new(History)], None);
    w.say("f1", "Hi");
    w.change("f1");
    assert_eq!(w.call("ada", "comments.list", json!({"on": {"type": "files.file", "id": "f1"}})).unwrap()["comments"].as_array().unwrap().len(), 1);
    assert_eq!(w.call("ada", "history.list", json!({"in": {"type": "files.folder", "id": "docs"}})).unwrap()["entries"].as_array().unwrap().len(), 1);
}

/// Whatever a plugin hands over as being in a whole, each one is asked about: what the person may not see is left out without a word, and what
/// nobody can say anything of is named as missing.
#[test]
fn everything_in_a_whole_is_for_who_may_see_that_one() {
    let w = World::with(vec![Arc::new(Files), Arc::new(Comments), Arc::new(Things), Arc::new(Scan("@test/scan"))], None);
    w.say("f1", "For all");
    w.say("hers", "For ada");
    let (ada, ben) = (w.make("ada", "files.folder", "with hers"), w.make("ben", "files.folder", "with hers"));
    assert_eq!((count(&ada, "files"), count(&ada, "comments"), &ada["incomplete"]), (2, 2, &json!([])));
    assert_eq!((count(&ben, "files"), count(&ben, "comments"), &ben["incomplete"]), (1, 1, &json!([])));
    assert!(!ben["parts"].to_string().contains("hers"), "{ben}");
    let got = w.make("ada", "files.folder", "with unsure");
    assert_eq!(got["parts"], json!({"files": []}));
    assert!(["files", "comments"].iter().all(|p| got["incomplete"].as_array().unwrap().contains(&json!(p))), "{got}");
    assert_eq!(w.call("ada", "exports.make", json!({"on": {"type": "files.file", "id": "unsure"}})).unwrap_err().category, Category::Internal);
    // a refusal to export must not tell a stranger that there is something
    let why = |id: &str| w.call("eve", "exports.make", json!({"on": {"type": "files.file", "id": id}})).unwrap_err();
    assert_eq!(serde_json::to_string(&why("sealed")).unwrap(), serde_json::to_string(&why("f1")).unwrap());
}
