// SPDX-License-Identifier: Apache-2.0
//! Documents belong to projects the product answers for through `docs.project`. What binds waits for the person's yes, and that yes is
//! for exactly the draft they saw.
use nuah_adapters::*;
use nuah_docs::Docs;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;

/// A product with two projects: `shop` (sam and kim) and `film` (kim alone). A decision binds, a note does not.
#[derive(Default)]
struct Now {
    off: AtomicBool,
    anyone: AtomicBool,
    gone: AtomicBool,
}
struct Product(Arc<Now>);
fn members(p: &str) -> &'static [&'static str] {
    match p {
        "shop" => &["sam", "kim"],
        "film" => &["kim"],
        _ => &[],
    }
}
impl Plugin for Product {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/product", "version": "0.1.0", "name": "Product", "namespaces": ["product"], "provides": [{"extension_point": "docs.project"}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let now = self.0.clone();
        b.provide("docs.project", move |tx, i| {
            let (me, p) = (tx.who().subject.clone(), i["project"].as_str().unwrap_or(""));
            if now.gone.load(SeqCst) || !members(p).contains(&me.as_str()) {
                return Err(Error::not_found("project"));
            }
            let mut out = json!({"type": "product.project", "id": p, "name": p, "audience": {"type": "subject", "subject": me}, "off": now.off.load(SeqCst),
                "kinds": [{"id": "decision", "title": "Decision", "binding": true}, {"id": "note", "title": "Note", "binding": false}]});
            if now.anyone.load(SeqCst) {
                out["approval"] = json!("anyone");
            }
            Ok(out)
        });
    }
}

struct World(Core, Arc<Now>, Arc<FixedClock>);
impl World {
    fn new() -> World {
        let (now, clock) = (Arc::new(Now::default()), FixedClock::at(1_800_000_000_000));
        let catalog = Catalog(vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(nuah_access::Access), Arc::new(Docs), Arc::new(Product(now.clone()))]);
        let mut p = Profile { name: "t".into(), enabled: catalog.0.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
        p.grants.insert("@nuah/docs".into(), vec!["emit".into()]);
        World(Core::start(&Distribution { name: "t".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("start failed: {p:#?}")), now, clock)
    }
    /// Each call is a second later than the one before.
    fn ask(&self, w: &Identity, op: &str, i: Value) -> Result<Value> {
        self.2.advance(1000);
        self.0.call_as(w, op, i, None).map(|r| r.output)
    }
    fn call(&self, w: &Identity, op: &str, i: Value) -> Value {
        self.ask(w, op, i).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    fn why(&self, w: &Identity, op: &str, i: Value) -> String {
        let e = self.ask(w, op, i).expect_err(op);
        e.reason.unwrap_or(format!("{:?}", e.category))
    }
    fn decision(&self, w: &Identity, title: &str, text: &str) -> Value {
        self.call(w, "docs.write", json!({"project": "shop", "kind": "decision", "title": title, "text": text, "why": "because"}))
    }
    fn note(&self, w: &Identity, title: &str, text: &str) -> Value {
        self.call(w, "docs.write", json!({"project": "shop", "kind": "note", "title": title, "text": text}))
    }
    fn list(&self, w: &Identity) -> Value {
        self.call(w, "docs.list", json!({"project": "shop"}))
    }
}
fn who(n: &str) -> Identity {
    Identity::new(n, n, &["member"])
}
/// Sam, but not sam's own hand: work under an approval, a key, a plugin.
fn others() -> [Identity; 3] {
    let (mut turn, mut key, mut acting) = (who("sam"), who("sam"), who("sam"));
    turn.via = Some("delegation:x".into());
    key.via = Some("key:x".into());
    acting.acting_for = Some("sam".into());
    [turn, key, acting]
}
fn doc(n: &Value, more: Value) -> Value {
    let mut i = json!({"project": "shop", "number": n["number"]});
    i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    i
}

#[test]
fn a_binding_kind_waits_for_a_yes_and_another_counts_at_once() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Host the files", "On our own server.");
    assert_eq!((&d["number"], &d["current"], &d["draft"], &d["rev"]), (&json!(1), &Value::Null, &json!(true), &json!(1)));
    let d = w.call(&sam, "docs.approve", doc(&d, json!({"rev": 1})));
    assert_eq!((&d["current"], &d["draft"], &d["rev"]), (&json!(1), &json!(false), &json!(2)));
    let got = w.call(&sam, "docs.get", doc(&d, json!({})));
    assert_eq!((&got["shown"], &got["text"], &got["approved_by"], &got["title"]), (&json!("current"), &json!("On our own server."), &json!("sam"), &json!("Host the files")));
    let n = w.note(&sam, "Players", "Three compared.");
    assert_eq!((&n["number"], &n["current"], &n["draft"]), (&json!(2), &json!(1), &json!(false)));
    assert_eq!(w.call(&sam, "docs.get", doc(&n, json!({})))["approved_by"], Value::Null);
    assert_eq!(w.why(&sam, "docs.write", json!({"project": "shop", "kind": "poem", "title": "x", "text": "y"})), "docs.bad_kind");
    assert_eq!(w.why(&sam, "docs.write", doc(&n, json!({"kind": "decision", "base": 1}))), "docs.kind_fixed");
}

#[test]
fn an_approval_is_for_exactly_the_draft_that_was_shown() {
    let (w, sam, [agent, ..]) = (World::new(), who("sam"), others());
    let d = w.decision(&sam, "Comments", "Allowed.");
    let later = w.call(&agent, "docs.write", doc(&d, json!({"text": "Not allowed.", "base": 1})));
    assert_eq!((&later["rev"], &later["draft_by_agent"]), (&json!(2), &json!(true)));
    assert_eq!(w.why(&sam, "docs.approve", doc(&d, json!({"rev": 1}))), "docs.stale");
    assert_eq!(w.call(&sam, "docs.get", doc(&d, json!({})))["current"], Value::Null);
    w.call(&sam, "docs.approve", doc(&d, json!({"rev": 2})));
    assert_eq!(w.why(&sam, "docs.approve", doc(&d, json!({"rev": 2}))), "docs.no_draft");
    // the title and the reason were left out of the change, so they are those of the draft before
    let got = w.call(&sam, "docs.get", doc(&d, json!({})));
    assert_eq!((&got["text"], &got["title"], &got["why"]), (&json!("Not allowed."), &json!("Comments"), &json!("because")));
}

#[test]
fn two_writers_from_the_same_text_do_not_overwrite_each_other() {
    let (w, sam, kim) = (World::new(), who("sam"), who("kim"));
    let d = w.decision(&sam, "Colour", "Blue.");
    assert_eq!(w.call(&sam, "docs.write", doc(&d, json!({"text": "Green.", "base": 1})))["rev"], 2);
    assert_eq!(w.why(&kim, "docs.write", doc(&d, json!({"text": "Red.", "base": 1}))), "docs.stale");
    assert_eq!(w.why(&kim, "docs.write", doc(&d, json!({"text": "Red."}))), "docs.stale");
    assert_eq!(w.call(&sam, "docs.get", doc(&d, json!({"draft": true})))["text"], "Green.");
}

#[test]
fn only_the_person_approves() {
    let (w, sam) = (World::new(), who("sam"));
    for not_sam in others() {
        let d = w.decision(&not_sam, "Mine", "Text.");
        assert_eq!(w.why(&not_sam, "docs.approve", doc(&d, json!({"rev": 1}))), "docs.only_person");
        // a draft that never counted is its writer's to throw away
        let other = w.decision(&not_sam, "Not kept", "Text.");
        assert_eq!(w.call(&not_sam, "docs.draft.drop", doc(&other, json!({"rev": 1})))["gone"], true);
        assert_eq!(w.why(&sam, "docs.get", doc(&other, json!({}))), "docs.none");
        // one beside a text that counts is not
        w.call(&sam, "docs.approve", doc(&d, json!({"rev": 1})));
        w.call(&not_sam, "docs.write", doc(&d, json!({"text": "Other.", "base": 2})));
        assert_eq!(w.why(&not_sam, "docs.draft.drop", doc(&d, json!({"rev": 3}))), "docs.only_person");
        assert_eq!(w.call(&sam, "docs.draft.drop", doc(&d, json!({"rev": 3})))["gone"], false);
        let left = w.call(&sam, "docs.get", doc(&d, json!({})));
        assert_eq!((&left["text"], &left["draft"], &left["rev"]), (&json!("Text."), &json!(false), &json!(4)));
    }
}

#[test]
fn versions_are_never_rewritten() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "First name", "First words.");
    w.call(&sam, "docs.approve", doc(&d, json!({"rev": 1})));
    w.call(&sam, "docs.write", doc(&d, json!({"title": "Second name", "text": "Second words.", "why": "changed", "base": 2})));
    let row = &w.list(&sam)["docs"][0];
    assert_eq!((&row["title"], &row["draft"]), (&json!("First name"), &json!(true)), "what counts gives the title, not the draft");
    w.call(&sam, "docs.approve", doc(&d, json!({"rev": 3})));
    let first = w.call(&sam, "docs.get", doc(&d, json!({"version": 1})));
    assert_eq!((&first["text"], &first["title"], &first["why"], &first["approved_by"], &first["shown"]), (&json!("First words."), &json!("First name"), &json!("because"), &json!("sam"), &json!("version")));
    let all = w.call(&sam, "docs.versions", doc(&d, json!({})));
    assert_eq!(all["versions"].as_array().unwrap().iter().map(|v| v["version"].as_i64().unwrap()).collect::<Vec<_>>(), [2, 1]);
    assert_eq!(w.why(&sam, "docs.get", doc(&d, json!({"version": 9}))), "docs.no_version");
    assert_eq!(w.why(&sam, "docs.get", doc(&d, json!({"draft": true}))), "docs.no_draft");
}

#[test]
fn a_document_of_a_project_one_cannot_see_is_not_there() {
    let (w, sam, kim) = (World::new(), who("sam"), who("kim"));
    let secret = w.call(&kim, "docs.write", json!({"project": "film", "kind": "note", "title": "Ending", "text": "He wakes up."}));
    let told = |i: Value, op: &str| w.ask(&sam, op, i).map_err(|e| (e.category, e.reason, e.message)).expect_err(op);
    for (op, more) in [("docs.list", json!({})), ("docs.get", json!({"number": 1})), ("docs.versions", json!({"number": 1})), ("docs.write", json!({"kind": "note", "title": "a", "text": "b"})), ("docs.approve", json!({"number": 1, "rev": 1}))] {
        let of = |p: &str| {
            let mut i = more.clone();
            i["project"] = json!(p);
            i
        };
        assert_eq!(told(of("film"), op), told(of("nowhere"), op), "{op}");
    }
    assert_eq!(told(json!({"project": "shop", "id": secret["id"]}), "docs.get"), told(json!({"project": "shop", "id": "made-up"}), "docs.get"));
}

#[test]
fn a_product_may_let_anyone_approve() {
    let (w, [agent, ..]) = (World::new(), others());
    w.1.anyone.store(true, SeqCst);
    let d = w.decision(&agent, "Fast", "Text.");
    assert_eq!(w.call(&agent, "docs.approve", doc(&d, json!({"rev": 1})))["current"], 1);
}

#[test]
fn off_refuses_reads_and_writes_and_loses_nothing() {
    let (w, sam) = (World::new(), who("sam"));
    let d = w.decision(&sam, "Kept", "Text.");
    let before = w.list(&sam);
    w.1.off.store(true, SeqCst);
    for (op, i) in [
        ("docs.write", json!({"project": "shop", "kind": "note", "title": "a", "text": "b"})), ("docs.approve", doc(&d, json!({"rev": 1}))), ("docs.draft.drop", doc(&d, json!({"rev": 1}))),
        ("docs.get", doc(&d, json!({}))), ("docs.versions", doc(&d, json!({}))), ("docs.list", json!({"project": "shop"})),
    ] {
        assert_eq!(w.why(&sam, op, i), "docs.off", "{op}");
    }
    w.1.off.store(false, SeqCst);
    assert_eq!(w.list(&sam), before);
}
