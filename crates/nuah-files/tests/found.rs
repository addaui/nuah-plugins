// SPDX-License-Identifier: Apache-2.0
//! A file is found by its name by the person it belongs to and nobody else, and no longer once it is deleted. The index hears its name and
//! type, never what is in it.
use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_adapters::*;
use nuah_entities::Entities;
use nuah_files::{Files, FilesDb};
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

/// `told`: the files may tell what they have, and the index hears it.
fn core(db: &std::path::Path, told: bool) -> Core {
    let catalog = Catalog(vec![Arc::new(AdapterSqlite), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Files), Arc::new(FilesDb), Arc::new(Entities)]);
    let enabled = ["@nuah/db-sqlite", "@nuah/auth-local", "@nuah/policy-roles", "@nuah/clock-system", "@nuah/ids-random", "@nuah/files", "@nuah/files-db", "@nuah/entities"];
    let mut p = Profile { name: "test".into(), enabled: enabled.map(String::from).to_vec(), ..Default::default() };
    p.settings.insert("@nuah/db-sqlite".into(), json!({"path": db.display().to_string()}));
    if told {
        p.grants.insert("@nuah/files".into(), vec!["emit".into()]);
        p.grants.insert("@nuah/entities".into(), ["announced", "removed"].iter().map(|k| format!("event:@nuah/files:files.{k}")).collect());
    }
    Core::start(&Distribution { name: "test".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("start failed: {p:#?}"))
}

struct Folder(std::path::PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let at = std::env::temp_dir().join(format!("nuah-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).unwrap();
        Folder(at)
    }
    fn db(&self) -> std::path::PathBuf {
        self.0.join("test.db")
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn call(c: &Core, who: &str, op: &str, input: Value) -> Value {
    let role = if who == "root" { "admin" } else { "member" };
    let out = c.call_as(&Identity::new(who, who, &[role]), op, input, None).unwrap_or_else(|e| panic!("{op}: {e:?}")).output;
    c.drain_listeners().unwrap();
    out
}

fn put(c: &Core, who: &str, name: &str) -> String {
    call(c, who, "files.put", json!({"name": name, "data": STANDARD.encode(b"a walrus sleeps")}))["id"].as_str().unwrap().to_string()
}

fn found(c: &Core, who: &str, q: &str) -> Vec<String> {
    call(c, who, "entities.find", json!({"q": q}))["items"].as_array().unwrap().iter().map(|x| x["label"].as_str().unwrap().to_string()).collect()
}

#[test]
fn a_person_finds_their_file_by_its_name_and_nobody_else_does() {
    let f = Folder::new("found");
    let c = core(&f.db(), true);
    let id = put(&c, "sam", "Budget 2027.txt");
    let one = call(&c, "sam", "entities.find", json!({"q": "budget"}))["items"][0].clone();
    assert_eq!((&one["type"], &one["id"], &one["label"], &one["context"]), (&json!("files.file"), &json!(id), &json!("Budget 2027.txt"), &json!({"type": "text/plain"})));
    for other in ["kim", "root"] {
        assert!(found(&c, other, "budget").is_empty(), "{other}");
        assert_eq!(call(&c, other, "entities.get", json!({"kind": "files.file", "id": id})), json!({"private": true}));
    }
    assert!(found(&c, "sam", "walrus").is_empty(), "what is in a file is not told");
    call(&c, "sam", "files.delete", json!({"id": id}));
    assert!(found(&c, "sam", "budget").is_empty());
    assert_eq!(call(&c, "sam", "entities.get", json!({"kind": "files.file", "id": id})), json!({"missing": true}));
}

#[test]
fn an_upload_is_found_only_when_it_is_finished() {
    let f = Folder::new("pending");
    let c = core(&f.db(), true);
    let id = call(&c, "sam", "files.start", json!({"name": "film.txt"}))["id"].clone();
    call(&c, "sam", "files.append", json!({"id": id, "index": 0, "data": STANDARD.encode(b"x")}));
    assert!(found(&c, "sam", "film").is_empty());
    call(&c, "sam", "files.finish", json!({"id": id}));
    assert_eq!(found(&c, "sam", "film"), ["film.txt"]);
}

/// Files kept before anybody listened: each person's are told when they keep another, or all at once when asked for.
#[test]
fn files_from_before_become_findable_by_their_owner() {
    let f = Folder::new("before");
    let c = core(&f.db(), false);
    for n in 0..230 {
        put(&c, "sam", &format!("old {n}.txt"));
    }
    put(&c, "kim", "old letter.txt");
    assert!(found(&c, "sam", "old").is_empty());
    assert_eq!(call(&c, "sam", "files.announce", json!({})), json!({"announced": 0, "left": 230}), "nobody may be told, and it says so");
    drop(c);

    let c = core(&f.db(), true);
    assert_eq!(call(&c, "sam", "files.announce", json!({})), json!({"announced": 200, "left": 30}));
    assert_eq!(call(&c, "sam", "files.announce", json!({})), json!({"announced": 30, "left": 0}));
    assert_eq!(call(&c, "sam", "files.announce", json!({})), json!({"announced": 0, "left": 0}));
    assert_eq!(found(&c, "sam", "old 229"), ["old 229.txt"]);
    assert!(found(&c, "kim", "old").is_empty());
    put(&c, "kim", "new.txt");
    assert_eq!(found(&c, "kim", "old"), ["old letter.txt"], "keeping another file is enough");
}
