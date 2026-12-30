// SPDX-License-Identifier: Apache-2.0
//! Tasks belong to projects the product answers for through `tasks.project`; an agent writes plain text, finds a task by
//! its number, reads compact lists and appends notes.
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_tasks::Tasks;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// A product with two projects: `shop` (sam and kim) and `film` (kim alone). `old` (sam) is gone once `GONE` is set.
static GONE: AtomicBool = AtomicBool::new(false);
/// `quiet` (sam) has its tasks switched off once this is set.
static OFF: AtomicBool = AtomicBool::new(false);
struct Product;
fn members(p: &str) -> Vec<&'static str> {
    match p {
        "shop" => vec!["sam", "kim"],
        "film" => vec!["kim"],
        "old" | "quiet" => vec!["sam"],
        _ => vec![],
    }
}
impl Plugin for Product {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/product", "version": "0.1.0", "name": "Product", "namespaces": ["product"],
            "provides": [{"extension_point": "tasks.project"}]}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("tasks.project", |tx, i| {
            let me = tx.who().subject.clone();
            let p = i["project"].as_str().unwrap_or("");
            let statuses = json!([{"id": "todo", "name": "To do"}, {"id": "doing", "name": "Doing"}, {"id": "done", "name": "Done"}]);
            let mine: Vec<Value> = ["shop", "film"].iter().filter(|p| members(p).contains(&me.as_str())).map(|p| json!({"id": p, "name": p, "statuses": statuses})).collect();
            let people: Vec<Value> = members(p).iter().map(|s| json!({"subject": s})).collect();
            match i["action"].as_str() {
                Some("list") => Ok(json!({"projects": mine})),
                Some("members") => Ok(json!({"members": people})),
                _ => {
                    if (p == "old" && GONE.load(Ordering::SeqCst)) || !members(p).contains(&me.as_str()) {
                        return Err(Error::not_found("project"));
                    }
                    Ok(json!({"id": p, "name": p, "statuses": statuses, "attributes": [{"key": "size", "label": "Size", "type": "number"}], "off": p == "quiet" && OFF.load(Ordering::SeqCst),
                        "audience": {"type": "subject", "subject": me}}))
                }
            }
        });
    }
}

fn core() -> Core {
    let catalog = Catalog(vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Tasks), Arc::new(Product)]);
    let mut p = Profile {
        name: "test".into(),
        enabled: ["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-roles", "@nuah/clock-system", "@nuah/ids-random", "@nuah/tasks", "@test/product"].map(String::from).to_vec(),
        ..Default::default()
    };
    p.grants.insert("@nuah/tasks".into(), vec!["emit".into()]);
    Core::start(&Distribution { name: "test".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("start failed: {p:#?}"))
}

fn who(n: &str) -> Identity {
    Identity::new(n, n, &["member"])
}

fn call(c: &Core, w: &Identity, op: &str, input: Value) -> Result<Value> {
    c.call_as(w, op, input, None).map(|r| r.output)
}

fn reason(c: &Core, w: &Identity, op: &str, input: Value) -> String {
    let e = call(c, w, op, input).expect_err(op);
    e.reason.unwrap_or(format!("{:?}", e.category))
}

#[test]
fn tasks_live_in_the_products_projects_and_only_their_members_reach_them() {
    let c = core();
    let (sam, kim) = (who("sam"), who("kim"));
    let t = call(&c, &sam, "tasks.create", json!({"project": "shop", "title": "Price the mugs", "text": "Check the supplier.\n\nThen the shop."})).unwrap();
    assert_eq!((t["status"].as_str(), t["number"].as_i64()), (Some("todo"), Some(1)));
    assert_eq!(t["description"]["content"].as_array().unwrap().len(), 3);
    // kim is a member of shop; sam is not of film
    assert_eq!(call(&c, &kim, "tasks.get", json!({"project": "shop", "number": 1})).unwrap()["title"], "Price the mugs");
    assert_eq!(reason(&c, &sam, "tasks.create", json!({"project": "film", "title": "x"})), "NotFound");
    assert_eq!(reason(&c, &sam, "tasks.list", json!({"project": "film"})), "NotFound");
    assert_eq!(reason(&c, &sam, "tasks.create", json!({"project": "shop", "title": "x", "assignee": "lee"})), "tasks.assignee_not_member");
    // the last column is done
    let done = call(&c, &sam, "tasks.move", json!({"project": "shop", "number": 1, "status": "done"})).unwrap();
    assert!(done["completed_at"].is_i64());
    assert_eq!(call(&c, &sam, "tasks.stats", json!({"project": "shop"})).unwrap()["done"], 1);
}

#[test]
fn an_agent_reads_compact_lists_and_appends_notes() {
    let c = core();
    let sam = who("sam");
    call(&c, &sam, "tasks.create", json!({"project": "shop", "title": "One", "priority": 4, "due": "2026-12-09"})).unwrap();
    call(&c, &sam, "tasks.create", json!({"project": "shop", "title": "Two"})).unwrap();
    let list = call(&c, &sam, "tasks.list", json!({"project": "shop", "compact": true})).unwrap();
    assert_eq!(list["tasks"][0], json!({"id": list["tasks"][0]["id"], "n": 1, "title": "One", "status": "todo", "priority": 4, "due": "2026-12-09"}));
    assert_eq!(list["tasks"][1].as_object().unwrap().len(), 4);
    call(&c, &sam, "tasks.note", json!({"project": "shop", "number": 2, "text": "Asked the supplier."})).unwrap();
    call(&c, &sam, "tasks.note", json!({"project": "shop", "number": 2, "text": "They answered."})).unwrap();
    let notes = call(&c, &sam, "tasks.notes", json!({"project": "shop", "number": 2})).unwrap();
    assert_eq!(notes["notes"].as_array().unwrap().iter().map(|n| n["text"].as_str().unwrap()).collect::<Vec<_>>(), ["Asked the supplier.", "They answered."]);
    let q = call(&c, &sam, "tasks.query", json!({"project": "shop", "q": "two", "compact": true})).unwrap();
    assert_eq!(q["total"], 1);
    assert_eq!(reason(&c, &sam, "tasks.update", json!({"project": "shop", "number": 1, "text": "a", "description": null})), "Invalid");
    let up = call(&c, &sam, "tasks.update", json!({"project": "shop", "number": 1, "priority": 5, "compact": true})).unwrap();
    assert_eq!(up["priority"], 5);
    assert!(up.get("description").is_none(), "a compact answer is short");
    let up = call(&c, &sam, "tasks.update", json!({"project": "shop", "number": 1, "text": "Now with words"})).unwrap();
    assert_eq!(nuah_tasks::text_of(&up["description"]), "Now with words");
}

#[test]
fn the_product_clears_a_gone_project_and_a_member_who_left_but_cannot_clear_a_live_one() {
    let c = core();
    let (sam, kim) = (who("sam"), who("kim"));
    call(&c, &kim, "tasks.create", json!({"project": "film", "title": "Storyboard", "assignee": "kim"})).unwrap();
    assert_eq!(reason(&c, &kim, "tasks.member_left", json!({"project": "film", "subject": "kim"})), "tasks.still_member");
    assert!(call(&c, &kim, "tasks.member_left", json!({"project": "film", "subject": "lee"})).unwrap()["unassigned"] == 0);
    assert_eq!(reason(&c, &kim, "tasks.columns_free", json!({"project": "film", "statuses": [{"id": "done"}]})), "tasks.status_in_use");
    assert!(call(&c, &kim, "tasks.columns_free", json!({"project": "film", "statuses": [{"id": "todo"}, {"id": "done"}]})).is_ok());
    call(&c, &sam, "tasks.create", json!({"project": "old", "title": "Gone soon"})).unwrap();
    assert_eq!(reason(&c, &sam, "tasks.project_gone", json!({"project": "old"})), "tasks.project_exists");
    GONE.store(true, Ordering::SeqCst);
    assert_eq!(call(&c, &sam, "tasks.project_gone", json!({"project": "old"})).unwrap()["removed"], 1);
    GONE.store(false, Ordering::SeqCst);
    assert_eq!(call(&c, &sam, "tasks.list", json!({"project": "old"})).unwrap()["tasks"].as_array().unwrap().len(), 0);
}

#[test]
fn to_somebody_else_a_live_project_looks_gone_and_its_tasks_stay() {
    let c = core();
    let (sam, kim) = (who("sam"), who("kim"));
    let film = |more: Value| {
        let mut i = json!({"project": "film"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        i
    };
    call(&c, &kim, "tasks.labels.create", film(json!({"name": "red"}))).unwrap();
    let see = || ["tasks.list", "tasks.labels.list"].map(|op| call(&c, &kim, op, film(json!({}))).unwrap());
    // with a label and no task yet, and then with a task and a note
    let before = see();
    assert_eq!(call(&c, &sam, "tasks.project_gone", film(json!({}))).unwrap(), json!({"removed": 0}));
    assert_eq!(see(), before);
    call(&c, &kim, "tasks.create", film(json!({"title": "Storyboard"}))).unwrap();
    call(&c, &kim, "tasks.note", film(json!({"number": 1, "text": "Half done"}))).unwrap();
    let before = see();
    let told = call(&c, &sam, "tasks.project_gone", film(json!({}))).unwrap();
    assert_eq!(see(), before);
    assert_eq!(call(&c, &kim, "tasks.notes", film(json!({"number": 1}))).unwrap()["notes"].as_array().unwrap().len(), 1);
    // and nothing says that there is such a project
    assert_eq!(told, call(&c, &sam, "tasks.project_gone", json!({"project": "made-up"})).unwrap());
}

#[test]
fn a_project_with_tasks_off_can_be_read_and_not_written() {
    let (c, sam) = (core(), who("sam"));
    let q = |more: Value| {
        let mut i = json!({"project": "quiet"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        i
    };
    call(&c, &sam, "tasks.create", q(json!({"title": "Kept"}))).unwrap();
    call(&c, &sam, "tasks.note", q(json!({"number": 1, "text": "Hello"}))).unwrap();
    let label = call(&c, &sam, "tasks.labels.create", q(json!({"name": "red"}))).unwrap();
    let reads = [("tasks.get", json!({"number": 1})), ("tasks.list", json!({})), ("tasks.query", json!({})), ("tasks.notes", json!({"number": 1})), ("tasks.labels.list", json!({}))];
    let read = || reads.iter().map(|(op, i)| call(&c, &sam, op, q(i.clone())).unwrap()).collect::<Vec<_>>();
    let before = read();
    OFF.store(true, Ordering::SeqCst);
    for (op, i) in [
        ("tasks.create", json!({"title": "New"})), ("tasks.update", json!({"number": 1, "title": "New"})), ("tasks.move", json!({"number": 1, "status": "done"})), ("tasks.note", json!({"number": 1, "text": "x"})),
        ("tasks.remove", json!({"number": 1})), ("tasks.labels.create", json!({"name": "blue"})), ("tasks.labels.remove", json!({"id": label["id"]})),
    ] {
        assert_eq!(reason(&c, &sam, op, q(i)), "tasks.off", "{op}");
    }
    assert_eq!(read(), before);
    // the product's own housekeeping goes on
    assert_eq!(call(&c, &sam, "tasks.member_left", q(json!({"subject": "kim"}))).unwrap()["unassigned"], 0);
    assert_eq!(reason(&c, &sam, "tasks.project_gone", q(json!({}))), "tasks.project_exists");
    OFF.store(false, Ordering::SeqCst);
}
