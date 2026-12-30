// SPDX-License-Identifier: Apache-2.0
//! A person's files are kept in pieces behind `files.store`, typed from their bytes, counted against limits, and seen by
//! nobody else.
use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_adapters::*;
use nuah_files::{Files, FilesDb, CHUNK_BYTES};
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

fn core_with(settings: Value) -> Core {
    let catalog = Catalog(vec![
        Arc::new(AdapterMemory),
        Arc::new(AuthLocal),
        Arc::new(PolicyRoles),
        Arc::new(StdClock),
        Arc::new(StdIds),
        Arc::new(Files),
        Arc::new(FilesDb),
    ]);
    let mut p = Profile {
        name: "test".into(),
        enabled: ["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-roles", "@nuah/clock-system", "@nuah/ids-random", "@nuah/files", "@nuah/files-db"].map(String::from).to_vec(),
        ..Default::default()
    };
    if !settings.is_null() {
        p.settings.insert("@nuah/files".into(), settings);
    }
    Core::start(&Distribution { name: "test".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("start failed: {p:#?}"))
}

fn core() -> Core {
    core_with(Value::Null)
}

fn who(n: &str) -> Identity {
    Identity::new(n, n, &["member"])
}

fn call(c: &Core, w: &Identity, op: &str, input: Value) -> Result<Value> {
    c.call_as(w, op, input, None).map(|r| r.output)
}

fn reason(c: &Core, w: &Identity, op: &str, input: Value) -> String {
    call(c, w, op, input).expect_err(op).reason.unwrap_or_default()
}

fn b64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];

fn put(c: &Core, w: &Identity, name: &str, bytes: &[u8]) -> Value {
    call(c, w, "files.put", json!({"name": name, "data": b64(bytes)})).unwrap()
}

#[test]
fn a_file_comes_back_as_it_was_put() {
    let c = core();
    let sam = who("sam");
    let made = call(&c, &sam, "files.put", json!({"name": "../x/notes.md", "data": b64(b"# hi"), "space": "work", "source": {"kind": "chat", "id": "t1"}})).unwrap();
    assert_eq!(made["name"], "notes.md", "only the name, never a path");
    assert_eq!((made["type"].as_str(), made["kind"].as_str(), made["size"].as_u64()), (Some("text/markdown"), Some("document"), Some(4)));
    assert_eq!(made["source"], json!({"kind": "chat", "id": "t1"}));
    assert_eq!(made["space"], "work");
    let id = made["id"].as_str().unwrap();
    let read = call(&c, &sam, "files.read", json!({"id": id, "index": 0})).unwrap();
    assert_eq!((read["data"].as_str().unwrap(), read["pieces"].as_u64()), (b64(b"# hi").as_str(), Some(1)));
    assert_eq!(call(&c, &sam, "files.info", json!({"id": id})).unwrap()["name"], "notes.md");
}

#[test]
fn the_type_comes_from_the_bytes_and_pictures_are_never_taken_on_trust() {
    let c = core();
    let sam = who("sam");
    let cases: [(&str, Option<&str>, &[u8], &str, &str); 15] = [
        ("a.jpg", Some("image/jpeg"), PNG, "image/png", "image"),
        ("a.png", Some("image/png"), b"<script>", "application/octet-stream", "other"),
        ("a.pdf", None, b"%PDF-1.7 x", "application/pdf", "document"),
        ("t.csv", None, b"a,b\n1,2", "text/csv", "data"),
        ("d.json", None, b"{}", "application/json", "data"),
        ("s.svg", Some("image/svg+xml"), b"<svg/>", "text/plain", "document"),
        ("v.webm", Some("audio/webm"), &[0x1A, 0x45, 0xDF, 0xA3, 0], "audio/webm", "audio"),
        // a video is known by its container, whatever it is called; one that only says so is not believed
        ("loop.webm", Some("video/webm"), &[0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42], "video/webm", "other"),
        ("clip.mp4", None, &[0, 0, 0, 0x20, b'f', b't', b'y', b'p', b'i', b's', b'o', b'm', 0, 0, 2, 0], "video/mp4", "other"),
        ("fake.mp4", Some("video/mp4"), &[1, 2, 3, 0xff], "application/octet-stream", "other"),
        ("r.xlsx", None, b"PK\x03\x04\x00\x00", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "data"),
        ("b.bin", None, &[0, 1, 2, 0xff], "application/octet-stream", "other"),
        // text in an older encoding is still text; a declared kind of text wins over an ending it does not decide
        ("old.csv", Some("text/csv"), &[b'a', b',', 0xE3, b'\n'], "text/csv", "data"),
        ("feed.xml", Some("text/plain"), b"<a/>", "text/plain", "document"),
        ("n.txt", Some("text/x-markdown"), b"# a", "text/markdown", "document"),
    ];
    for (name, mime, bytes, want, kind) in cases {
        let mut input = json!({"name": name, "data": b64(bytes)});
        if let Some(m) = mime {
            input["type"] = json!(m);
        }
        let made = call(&c, &sam, "files.put", input).unwrap();
        assert_eq!((made["type"].as_str(), made["kind"].as_str()), (Some(want), Some(kind)), "{name}");
    }
}

#[test]
fn a_large_file_arrives_in_pieces_and_is_listed_only_when_finished() {
    let c = core();
    let sam = who("sam");
    let first = vec![b'a'; CHUNK_BYTES];
    let id = call(&c, &sam, "files.start", json!({"name": "big.txt"})).unwrap()["id"].as_str().unwrap().to_string();
    assert_eq!(reason(&c, &sam, "files.append", json!({"id": id, "index": 1, "data": b64(b"x")})), "files.out_of_order");
    call(&c, &sam, "files.append", json!({"id": id, "index": 0, "data": b64(&first)})).unwrap();
    call(&c, &sam, "files.append", json!({"id": id, "index": 1, "data": b64(b"tail")})).unwrap();
    assert_eq!(reason(&c, &sam, "files.append", json!({"id": id, "index": 2, "data": b64(b"more")})), "files.out_of_order", "a short piece is the last");
    assert_eq!(call(&c, &sam, "files.list", json!({})).unwrap()["files"], json!([]));
    assert!(call(&c, &sam, "files.read", json!({"id": id, "index": 0})).is_err(), "not read before it is finished");
    let done = call(&c, &sam, "files.finish", json!({"id": id})).unwrap();
    assert_eq!(done["size"].as_u64(), Some(CHUNK_BYTES as u64 + 4));
    let last = call(&c, &sam, "files.read", json!({"id": id, "index": 1})).unwrap();
    assert_eq!((last["data"].as_str().unwrap(), last["pieces"].as_u64()), (b64(b"tail").as_str(), Some(2)));
    assert_eq!(call(&c, &sam, "files.list", json!({})).unwrap()["files"].as_array().unwrap().len(), 1);
    assert_eq!(reason(&c, &sam, "files.finish", json!({"id": id})), "files.state");
    assert_eq!(reason(&c, &sam, "files.put", json!({"name": "over.txt", "data": b64(&vec![b'a'; CHUNK_BYTES + 1])})), "files.too_big");
}

#[test]
fn limits_hold_per_file_and_per_person_and_deleting_gives_the_room_back() {
    let c = core_with(json!({"max_file_mb": 1, "max_total_mb": 2}));
    let (sam, kim) = (who("sam"), who("kim"));
    let mb = vec![b'a'; 1 << 20];
    assert_eq!(reason(&c, &sam, "files.put", json!({"name": "a", "data": b64(&vec![b'a'; (1 << 20) + 1])})), "files.too_big");
    let one = put(&c, &sam, "one", &mb);
    put(&c, &sam, "two", &mb);
    assert_eq!(reason(&c, &sam, "files.put", json!({"name": "three", "data": b64(b"x")})), "files.full");
    put(&c, &kim, "theirs", b"x");
    let usage = call(&c, &sam, "files.usage", json!({})).unwrap();
    assert_eq!((usage["bytes"].as_u64(), usage["count"].as_u64(), usage["limit"].as_u64()), (Some(2 << 20), Some(2), Some(2 << 20)));
    call(&c, &sam, "files.delete", json!({"id": one["id"]})).unwrap();
    put(&c, &sam, "three", b"x");
    assert_eq!(call(&c, &sam, "files.usage", json!({})).unwrap()["count"].as_u64(), Some(2));
}

#[test]
fn one_person_never_sees_or_touches_anothers_files() {
    let c = core();
    let (sam, kim, root) = (who("sam"), who("kim"), Identity::new("root", "root", &["admin"]));
    let made = call(&c, &sam, "files.put", json!({"name": "secret.txt", "data": b64(b"s"), "origin": "old-1", "source": {"kind": "chat", "id": "t1"}})).unwrap();
    let id = made["id"].as_str().unwrap();
    for other in [&kim, &root] {
        for (op, input) in [
            ("files.info", json!({"id": id})),
            ("files.read", json!({"id": id, "index": 0})),
            ("files.delete", json!({"id": id})),
            ("files.append", json!({"id": id, "index": 1, "data": b64(b"x")})),
            ("files.find", json!({"origin": "old-1"})),
        ] {
            assert!(call(&c, other, op, input).is_err(), "{op}");
        }
        assert_eq!(call(&c, other, "files.list", json!({})).unwrap()["files"], json!([]));
        assert_eq!(call(&c, other, "files.delete_source", json!({"source": {"kind": "chat", "id": "t1"}})).unwrap()["removed"], 0);
    }
    assert_eq!(call(&c, &sam, "files.find", json!({"origin": "old-1"})).unwrap()["id"], made["id"]);
}

#[test]
fn the_list_filters_by_kind_space_and_source_counts_each_kind_and_pages() {
    let c = core();
    let sam = who("sam");
    put(&c, &sam, "p.png", PNG);
    call(&c, &sam, "files.put", json!({"name": "a.txt", "data": b64(b"a"), "source": {"kind": "chat", "id": "t1"}, "space": "work"})).unwrap();
    call(&c, &sam, "files.put", json!({"name": "b.txt", "data": b64(b"b"), "source": {"kind": "task", "id": "k1"}})).unwrap();
    let names = |input: Value| -> Vec<String> { call(&c, &sam, "files.list", input).unwrap()["files"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap().to_string()).collect() };
    assert_eq!(names(json!({"kind": "image"})), ["p.png"]);
    // a file made outside any space belongs to every one
    let in_work = names(json!({"space": "work"}));
    assert_eq!(in_work.len(), 3, "{in_work:?}");
    call(&c, &sam, "files.put", json!({"name": "home.txt", "data": b64(b"h"), "space": "home"})).unwrap();
    assert!(!names(json!({"space": "work"})).contains(&"home.txt".to_string()));
    call(&c, &sam, "files.delete_source", json!({"source": {"kind": "none", "id": "x"}})).unwrap();
    let home = call(&c, &sam, "files.list", json!({"space": "home"})).unwrap()["files"].as_array().unwrap().iter().find(|f| f["name"] == "home.txt").unwrap()["id"].clone();
    call(&c, &sam, "files.delete", json!({"id": home})).unwrap();
    assert_eq!(names(json!({"source": {"kind": "task", "id": "k1"}})), ["b.txt"]);
    let all = call(&c, &sam, "files.list", json!({"limit": 2})).unwrap();
    assert_eq!(all["files"].as_array().unwrap().len(), 2);
    let next = all["next"].as_u64().expect("more to come");
    assert_eq!(names(json!({"limit": 2, "after": next})).len(), 1);
    assert_eq!(call(&c, &sam, "files.usage", json!({})).unwrap()["kinds"], json!({"image": 1, "document": 2, "data": 0, "audio": 0, "other": 0}));
    assert_eq!(call(&c, &sam, "files.delete_source", json!({"source": {"kind": "chat", "id": "t1"}})).unwrap()["removed"], 1);
    assert_eq!(names(json!({"kind": "document"})), ["b.txt"]);
}

#[test]
fn an_upload_never_finished_is_removed_after_a_day() {
    let clock = FixedClock::at(1_000_000);
    let catalog = Catalog(vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(Files), Arc::new(FilesDb)]);
    let p = Profile { name: "test".into(), enabled: ["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-roles", "@nuah/clock-fixed", "@nuah/ids-random", "@nuah/files", "@nuah/files-db"].map(String::from).to_vec(), ..Default::default() };
    let c = Core::start(&Distribution { name: "test".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("start failed: {p:#?}"));
    let sam = who("sam");
    let old = call(&c, &sam, "files.start", json!({"name": "left.txt"})).unwrap()["id"].as_str().unwrap().to_string();
    call(&c, &sam, "files.append", json!({"id": old, "index": 0, "data": b64(b"abc")})).unwrap();
    assert_eq!(call(&c, &sam, "files.usage", json!({})).unwrap()["bytes"], 3);
    clock.advance(25 * 60 * 60 * 1000);
    call(&c, &sam, "files.start", json!({"name": "new.txt"})).unwrap();
    assert!(call(&c, &sam, "files.finish", json!({"id": old})).is_err());
    assert_eq!(call(&c, &sam, "files.usage", json!({})).unwrap()["bytes"], 0);
}

#[test]
fn an_administrator_sets_each_persons_room_or_no_limit_and_has_none_by_default() {
    let c = core_with(json!({"max_total_mb": 1}));
    let (sam, kim, boss) = (who("sam"), who("kim"), Identity::new("boss", "boss", &["admin"]));
    let mb = vec![b'a'; 1 << 20];
    // an administrator has no limit of their own
    put(&c, &boss, "a", &mb);
    put(&c, &boss, "b", &mb);
    assert!(call(&c, &boss, "files.usage", json!({})).unwrap()["limit"].is_null());
    // a member has the default, and may not set limits
    put(&c, &sam, "a", &mb);
    assert_eq!(reason(&c, &sam, "files.put", json!({"name": "b", "data": b64(b"x")})), "files.full");
    assert!(call(&c, &sam, "files.limits.set", json!({"subject": "sam", "unlimited": true})).is_err());
    // more room for sam, no limit for kim
    call(&c, &boss, "files.limits.set", json!({"subject": "sam", "mb": 3})).unwrap();
    put(&c, &sam, "b", &mb);
    assert_eq!(call(&c, &sam, "files.usage", json!({})).unwrap()["limit"].as_u64(), Some(3 << 20));
    call(&c, &boss, "files.limits.set", json!({"subject": "kim", "unlimited": true})).unwrap();
    put(&c, &kim, "a", &mb);
    put(&c, &kim, "b", &mb);
    let list = call(&c, &boss, "files.limits.list", json!({})).unwrap();
    assert_eq!(list["default_mb"], 1);
    assert_eq!(list["limits"].as_array().unwrap().len(), 2);
    assert_eq!(reason(&c, &boss, "files.limits.set", json!({"subject": "kim", "unlimited": true, "mb": 2})), "files.limit_both");
    // cleared back to the default
    call(&c, &boss, "files.limits.set", json!({"subject": "sam"})).unwrap();
    assert_eq!(reason(&c, &sam, "files.put", json!({"name": "c", "data": b64(b"x")})), "files.full");
    // an administrator can be given a limit too
    call(&c, &boss, "files.limits.set", json!({"subject": "boss", "mb": 2})).unwrap();
    assert_eq!(reason(&c, &boss, "files.put", json!({"name": "c", "data": b64(b"x")})), "files.full");
}

/// Keeps a file, as a document that shows a picture does.
struct Holder;
impl Plugin for Holder {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/holder", "version": "1", "name": "Holder", "namespaces": ["holder"],
            "permissions": {"holder.use": {"description": "Use it", "default": ["member"]}},
            "data": {"schema": {"version": 1, "collections": {"holder.items": {"type": "object", "properties": {"file": {"type": "string", "x-ref": {"to": "files.files", "as": "retains"}}}}}}},
            "operations": {"holder.hold": {"kind": "command", "permission": "holder.use", "description": "Hold", "input": {"type": "object"}}, "holder.drop": {"kind": "command", "permission": "holder.use", "description": "Drop", "input": {"type": "object"}}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("holder.hold", |tx, i| tx.put("holder.items", i["file"].as_str().unwrap(), json!({"file": i["file"]}), Expect::Any).map(|_| json!({})));
        b.op("holder.drop", |tx, i| tx.delete("holder.items", i["file"].as_str().unwrap()).map(|_| json!({})));
    }
}

/// A store outside the database: what it was told is done, whatever becomes of the call.
#[derive(Clone, Default)]
struct Disk(Arc<std::sync::Mutex<std::collections::BTreeMap<String, Value>>>);
impl Plugin for Disk {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/disk", "version": "1", "name": "Disk", "provides": [{"extension_point": "files.store"}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let disk = self.0.clone();
        b.provide("files.store", move |_, i| {
            let (mut kept, id) = (disk.lock().unwrap(), i["id"].as_str().unwrap().to_string());
            match i["action"].as_str() {
                Some("put") => drop(kept.insert(id, i["data"].clone())),
                Some("delete") => drop(kept.remove(&id)),
                _ => return Ok(json!({"data": kept.get(&id)})),
            }
            Ok(json!({}))
        });
    }
}

fn held() -> (Core, Disk) {
    let disk = Disk::default();
    let catalog = Catalog(vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Files), Arc::new(disk.clone()), Arc::new(Holder)]);
    let p = Profile { name: "test".into(), enabled: catalog.0.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
    (Core::start(&Distribution { name: "test".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("start failed: {p:#?}")), disk)
}

#[test]
fn a_refused_deletion_keeps_every_piece() {
    let ((c, disk), sam) = (held(), who("sam"));
    let id = put(&c, &sam, "a.png", PNG)["id"].clone();
    call(&c, &sam, "holder.hold", json!({"file": id})).unwrap();
    let before = call(&c, &sam, "files.usage", json!({})).unwrap();
    assert_eq!(reason(&c, &sam, "files.delete", json!({"id": id})), "files.in_use");
    assert_eq!(disk.0.lock().unwrap().len(), 1);
    assert_eq!(call(&c, &sam, "files.usage", json!({})).unwrap(), before);
    assert_eq!(call(&c, &sam, "files.read", json!({"id": id, "index": 0})).unwrap()["data"], b64(PNG));
    call(&c, &sam, "holder.drop", json!({"file": id})).unwrap();
    call(&c, &sam, "files.delete", json!({"id": id})).unwrap();
    assert_eq!(disk.0.lock().unwrap().len(), 0);
}

#[test]
fn a_source_with_many_files_in_use_loses_all_the_others() {
    let ((c, disk), sam) = (held(), who("sam"));
    let source = json!({"kind": "chat", "id": "t1"});
    for n in 0..230 {
        let id = call(&c, &sam, "files.put", json!({"name": "a.png", "data": b64(PNG), "source": source})).unwrap()["id"].clone();
        if n % 2 == 0 {
            call(&c, &sam, "holder.hold", json!({"file": id})).unwrap();
        }
    }
    assert_eq!(call(&c, &sam, "files.delete_source", json!({"source": source})).unwrap(), json!({"removed": 115, "kept": 115}));
    assert_eq!(disk.0.lock().unwrap().len(), 115);
    assert_eq!(call(&c, &sam, "files.usage", json!({})).unwrap()["count"], 115);
}
