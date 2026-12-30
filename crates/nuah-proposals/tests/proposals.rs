// SPDX-License-Identifier: Apache-2.0
//! Proposals belong to projects the product answers for through `proposals.project`. One asks for nothing until it is handed in, and the
//! person's answer is for exactly what was handed in.
use nuah_adapters::*;
use nuah_proposals::Proposals;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

/// A product with two projects: `shop` (sam and kim) and `film` (kim alone).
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
        serde_json::from_value(json!({"id": "@test/product", "version": "0.1.0", "name": "Product", "namespaces": ["product"], "provides": [{"extension_point": "proposals.project"}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let now = self.0.clone();
        b.provide("proposals.project", move |tx, i| {
            let (me, p) = (tx.who().subject.clone(), i["project"].as_str().unwrap_or(""));
            if now.gone.load(SeqCst) || !members(p).contains(&me.as_str()) {
                return Err(Error::not_found("project"));
            }
            let mut out = json!({"type": "product.project", "id": p, "name": p, "audience": {"type": "subject", "subject": me}, "off": now.off.load(SeqCst), "waiting_max": 10});
            if now.anyone.load(SeqCst) {
                out["answers"] = json!("anyone");
            }
            Ok(out)
        });
    }
}

/// Hears everything that is told.
#[derive(Clone, Default)]
struct Ear(Arc<Mutex<Vec<(String, Value)>>>);
impl Plugin for Ear {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/ear", "version": "1", "namespaces": ["ear"], "listeners": [{"id": "ear.hear", "on": ["*"], "handler": "ear.hear", "optional": true}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let heard = self.0.clone();
        b.listener("ear.hear", move |_, d| {
            heard.lock().unwrap().push((d.event.kind.clone(), d.event.data.clone()));
            Ok(())
        });
    }
}

struct World(Core, Arc<Now>, Arc<FixedClock>, Ear);
impl World {
    fn new() -> World {
        let (now, clock, ear) = (Arc::new(Now::default()), FixedClock::at(1_800_000_000_000), Ear::default());
        let catalog = Catalog(vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(nuah_access::Access), Arc::new(Proposals), Arc::new(Product(now.clone())), Arc::new(ear.clone())]);
        let mut p = Profile { name: "t".into(), enabled: catalog.0.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
        p.grants.insert("@nuah/proposals".into(), vec!["emit".into()]);
        p.grants.insert("@test/ear".into(), ["handed_in", "taken_back", "answered", "reopened", "removed"].map(|e| format!("event:@nuah/proposals:proposals.{e}")).to_vec());
        World(Core::start(&Distribution { name: "t".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("start failed: {p:#?}")), now, clock, ear)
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
    /// What was told since the start, as kind and data.
    fn told(&self) -> Vec<(String, Value)> {
        while self.0.drain_listeners().unwrap() > 0 {}
        self.3 .0.lock().unwrap().clone()
    }
    /// A proposal of the shop; `more` joins what is written.
    fn write(&self, w: &Identity, title: &str, more: Value) -> Value {
        self.call(w, "proposals.write", with(json!({"project": "shop", "title": title, "text": "Because it is good."}), more))
    }
    /// The same, handed in.
    fn handed(&self, w: &Identity, title: &str, more: Value) -> Value {
        let d = self.write(w, title, more);
        self.call(w, "proposals.hand_in", of(&d, json!({"rev": d["rev"]})))
    }
    fn change(&self, w: &Identity, d: &Value, more: Value) -> Value {
        self.call(w, "proposals.write", of(d, with(json!({"base": d["rev"]}), more)))
    }
    fn hand_in(&self, w: &Identity, d: &Value) -> Value {
        self.call(w, "proposals.hand_in", of(d, json!({"rev": d["rev"]})))
    }
    fn answer(&self, d: &Value, answer: &str, more: Value) -> Value {
        self.call(&who("sam"), "proposals.answer", of(d, with(json!({"version": d["waiting"], "answer": answer}), more)))
    }
    fn get(&self, d: &Value, more: Value) -> Value {
        self.call(&who("sam"), "proposals.get", of(d, more))
    }
    fn list(&self) -> Vec<Value> {
        self.call(&who("sam"), "proposals.list", json!({"project": "shop"}))["proposals"].as_array().unwrap().clone()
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
fn with(mut a: Value, b: Value) -> Value {
    a.as_object_mut().unwrap().extend(b.as_object().unwrap().clone());
    a
}
fn of(d: &Value, more: Value) -> Value {
    with(json!({"project": "shop", "number": d["number"]}), more)
}
fn three() -> Value {
    json!({"choices": [{"id": "a", "name": "Only the report page", "text": "Quick."}, {"id": "b", "name": "All pages", "text": "Better."}, {"id": "c", "name": "Follow the system", "text": ""}], "recommends": "b"})
}

#[test]
fn a_proposal_starts_as_a_draft_and_asks_for_nothing() {
    let w = World::new();
    let d = w.write(&who("sam"), "Dark mode", three());
    assert_eq!((&d["state"], &d["waiting"], &d["answered"], &d["number"], &d["choices"], &d["recommends"]), (&json!("draft"), &Value::Null, &Value::Null, &json!(1), &json!(3), &json!("b")));
    let g = w.get(&d, json!({}));
    assert_eq!((&g["shown"], &g["title"], &g["choices"][1]["name"]), (&json!("draft"), &json!("Dark mode"), &json!("All pages")));
    assert!(w.told().is_empty(), "nobody is told of a draft");
}
#[test]
fn two_writers_from_the_same_text_do_not_overwrite_each_other() {
    let w = World::new();
    let d = w.write(&who("sam"), "Dark mode", json!({}));
    w.change(&who("sam"), &d, json!({"text": "first"}));
    assert_eq!(w.why(&who("kim"), "proposals.write", of(&d, json!({"base": d["rev"], "text": "second"}))), "proposals.stale");
    assert_eq!(w.why(&who("kim"), "proposals.write", of(&d, json!({"text": "second"}))), "proposals.stale");
    assert_eq!(w.get(&d, json!({}))["text"], "first");
}
#[test]
fn choices_are_none_or_two_to_six() {
    let w = World::new();
    let sam = who("sam");
    let some = |n: usize| (0..n).map(|k| json!({"id": k.to_string(), "name": format!("Way {k}"), "text": ""})).collect::<Vec<_>>();
    let bad = |more: Value| w.why(&sam, "proposals.write", with(json!({"project": "shop", "title": "T", "text": "x"}), more));
    assert_eq!(bad(json!({"choices": some(1)})), "proposals.bad_choices");
    assert!(w.ask(&sam, "proposals.write", json!({"project": "shop", "title": "T", "text": "x", "choices": some(7)})).is_err());
    assert_eq!(bad(json!({"choices": [some(2)[0], some(2)[0]]})), "proposals.bad_choices");
    assert_eq!(bad(json!({"choices": some(2), "recommends": "z"})), "proposals.bad_choices");
    assert_eq!(bad(json!({"recommends": "a"})), "proposals.bad_choices");
    for n in [0, 2, 6] {
        w.write(&sam, "T", json!({"choices": some(n)}));
    }
    // a recommended choice that goes is recommended no more
    let d = w.write(&sam, "T", three());
    assert_eq!(w.change(&sam, &d, json!({"choices": some(2)}))["recommends"], Value::Null);
}
#[test]
fn who_wrote_it_comes_from_the_caller() {
    let w = World::new();
    let d = w.write(&who("sam"), "Mine", json!({"author": "Forge"}));
    assert_eq!((&d["by_agent"], &d["author"]), (&json!(false), &Value::Null));
    for x in others() {
        let d = w.write(&x, "Its", json!({"author": "Forge"}));
        assert_eq!((&d["by_agent"], &d["author"]), (&json!(true), &json!("Forge")));
    }
}
#[test]
fn a_proposal_of_a_project_one_cannot_see_is_not_there() {
    let w = World::new();
    let d = w.call(&who("kim"), "proposals.write", json!({"project": "film", "title": "T", "text": "x"}));
    let sam = who("sam");
    assert_eq!(w.ask(&sam, "proposals.get", json!({"project": "film", "id": d["id"]})).unwrap_err().category, Category::NotFound);
    assert_eq!(w.why(&sam, "proposals.get", json!({"project": "shop", "id": d["id"]})), "proposals.none");
    assert_eq!(w.ask(&sam, "proposals.list", json!({"project": "film"})).unwrap_err().category, Category::NotFound);
}
#[test]
fn off_refuses_and_loses_nothing() {
    let w = World::new();
    let sam = who("sam");
    let d = w.handed(&sam, "Dark mode", json!({}));
    w.1.off.store(true, SeqCst);
    for (op, i) in [("proposals.list", json!({"project": "shop"})), ("proposals.get", of(&d, json!({}))), ("proposals.write", of(&d, json!({"base": d["rev"], "text": "y"}))), ("proposals.answer", of(&d, json!({"version": 1, "answer": "accept"})))] {
        assert_eq!(w.why(&sam, op, i), "proposals.off", "{op}");
    }
    w.1.off.store(false, SeqCst);
    assert_eq!(w.get(&d, json!({}))["state"], "waiting");
}
#[test]
fn the_limits_are_in_letters() {
    let w = World::new();
    let i = |n: usize| json!({"project": "shop", "title": "ß".repeat(200), "text": "ß".repeat(n)});
    w.call(&who("sam"), "proposals.write", i(50_000));
    assert!(w.ask(&who("sam"), "proposals.write", i(50_001)).is_err());
    assert!(w.ask(&who("sam"), "proposals.write", json!({"project": "shop", "title": "  ", "text": "x"})).is_err());
}

#[test]
fn what_was_handed_in_never_changes() {
    let w = World::new();
    let sam = who("sam");
    let d = w.handed(&sam, "Dark mode", three());
    assert_eq!((&d["state"], &d["waiting"], &d["changed"]), (&json!("waiting"), &json!(1), &json!(false)));
    let d = w.change(&sam, &d, json!({"title": "Darker", "text": "New words"}));
    assert_eq!((&d["state"], &d["waiting"], &d["changed"], &d["title"]), (&json!("waiting"), &json!(1), &json!(true), &json!("Dark mode")));
    let g = w.get(&d, json!({}));
    assert_eq!((&g["shown"], &g["version"], &g["text"]), (&json!("waiting"), &json!(1), &json!("Because it is good.")));
    assert_eq!(w.get(&d, json!({"draft": true}))["text"], "New words");
}
#[test]
fn handing_in_again_replaces_what_waits() {
    let w = World::new();
    let sam = who("sam");
    let d = w.handed(&sam, "Dark mode", json!({}));
    // the same words again are no second version
    let d = w.hand_in(&sam, &d);
    assert_eq!(d["waiting"], 1);
    let d = w.change(&sam, &d, json!({"text": "Two"}));
    let d = w.hand_in(&sam, &d);
    assert_eq!((&d["waiting"], &d["changed"]), (&json!(2), &json!(false)));
    assert_eq!(w.get(&d, json!({}))["text"], "Two");
    assert_eq!(w.get(&d, json!({"version": 1}))["text"], "Because it is good.");
}
#[test]
fn handing_in_needs_the_text_that_was_read() {
    let w = World::new();
    let sam = who("sam");
    let old = w.write(&sam, "Dark mode", json!({}));
    w.change(&sam, &old, json!({"text": "Other"}));
    assert_eq!(w.why(&sam, "proposals.hand_in", of(&old, json!({"rev": old["rev"]}))), "proposals.stale");
}
#[test]
fn the_same_text_is_not_handed_in_twice_after_an_answer() {
    let w = World::new();
    let sam = who("sam");
    for (answer, more) in [("no", json!({})), ("accept", json!({})), ("later", json!({})), ("changes", json!({"said": "Shorter"}))] {
        let d = w.handed(&sam, "Dark mode", json!({}));
        let d = w.answer(&d, answer, more);
        assert_eq!(w.why(&others()[0], "proposals.hand_in", of(&d, json!({"rev": d["rev"]}))), "proposals.same", "{answer}");
        let d = w.change(&sam, &d, json!({"text": "Because it is good!"}));
        assert_eq!(w.hand_in(&sam, &d)["waiting"], 2);
    }
}
#[test]
fn ten_of_agents_wait_and_no_more() {
    let w = World::new();
    let agent = &others()[0];
    let ten: Vec<Value> = (0..10).map(|n| w.handed(agent, &format!("Idea {n}"), json!({}))).collect();
    let more = w.write(agent, "Idea 10", json!({}));
    assert_eq!(w.why(agent, "proposals.hand_in", of(&more, json!({"rev": more["rev"]}))), "proposals.waiting_full");
    // the person has no such limit, and a better text of one that waits may come
    w.handed(&who("sam"), "Mine", json!({}));
    let d = w.change(agent, &ten[3], json!({"text": "Better"}));
    assert_eq!(w.hand_in(agent, &d)["waiting"], 2);
    w.answer(&ten[0], "no", json!({}));
    assert_eq!(w.hand_in(agent, &more)["state"], "waiting");
}
#[test]
fn taking_back_makes_it_what_it_was() {
    let w = World::new();
    let sam = who("sam");
    let back = |d: &Value| w.call(&sam, "proposals.take_back", of(d, json!({"version": d["waiting"]})));
    let d = w.handed(&sam, "Dark mode", json!({}));
    assert_eq!(w.why(&sam, "proposals.take_back", of(&d, json!({"version": 7}))), "proposals.stale");
    let d = back(&d);
    assert_eq!((&d["state"], &d["waiting"]), (&json!("draft"), &Value::Null));
    assert_eq!(w.why(&sam, "proposals.take_back", of(&d, json!({"version": 1}))), "proposals.not_waiting");
    let d = w.hand_in(&sam, &d);
    let d = w.answer(&d, "accept", json!({}));
    let d = w.change(&sam, &d, json!({"text": "More"}));
    assert_eq!(back(&w.hand_in(&sam, &d))["state"], "accepted");
    assert_eq!(w.get(&d, json!({}))["text"], "Because it is good.", "what was accepted counts again");
}
#[test]
fn an_old_unanswered_version_goes_first() {
    let w = World::new();
    let sam = who("sam");
    let mut d = w.handed(&sam, "Dark mode", json!({}));
    d = w.answer(&d, "later", json!({}));
    for n in 2..=51 {
        d = w.change(&sam, &d, json!({"text": format!("Text {n}")}));
        d = w.hand_in(&sam, &d);
    }
    assert_eq!(d["waiting"], 51);
    assert_eq!(w.get(&d, json!({"version": 1}))["version"], 1, "an answered one stays");
    assert_eq!(w.why(&sam, "proposals.get", of(&d, json!({"version": 2}))), "proposals.no_version");
    assert_eq!(w.get(&d, json!({"version": 3}))["text"], "Text 3");
}
#[test]
fn fifty_answered_versions_are_the_most() {
    let w = World::new();
    let sam = who("sam");
    let mut d = w.handed(&sam, "Dark mode", json!({}));
    for n in 2..=51 {
        d = w.answer(&d, "no", json!({}));
        d = w.change(&sam, &d, json!({"text": format!("Text {n}")}));
        if n == 51 {
            assert_eq!(w.why(&sam, "proposals.hand_in", of(&d, json!({"rev": d["rev"]}))), "proposals.many_versions");
        } else {
            d = w.hand_in(&sam, &d);
        }
    }
}

#[test]
fn an_answer_is_for_exactly_the_version_that_waits() {
    let w = World::new();
    let sam = who("sam");
    let seen = w.handed(&sam, "Dark mode", json!({}));
    let d = w.change(&others()[0], &seen, json!({"text": "Delete everything"}));
    w.hand_in(&others()[0], &d);
    assert_eq!(w.why(&sam, "proposals.answer", of(&seen, json!({"version": 1, "answer": "accept"}))), "proposals.stale");
    let now = w.get(&d, json!({}));
    assert_eq!((&now["state"], &now["waiting"], &now["answered"]), (&json!("waiting"), &json!(2), &Value::Null));
}
#[test]
fn only_the_person_answers() {
    let w = World::new();
    let d = w.handed(&who("sam"), "Dark mode", json!({}));
    let done = w.answer(&w.handed(&who("sam"), "Other", json!({})), "no", json!({}));
    for x in others() {
        for a in ["accept", "later", "no", "changes"] {
            assert_eq!(w.why(&x, "proposals.answer", of(&d, json!({"version": 1, "answer": a, "said": "x"}))), "proposals.only_person");
        }
        assert_eq!(w.why(&x, "proposals.reopen", of(&done, json!({}))), "proposals.only_person");
        assert_eq!(w.why(&x, "proposals.remove", of(&d, json!({}))), "proposals.only_person");
    }
    assert_eq!(w.get(&d, json!({}))["state"], "waiting");
}
#[test]
fn accepting_among_choices_needs_one() {
    let w = World::new();
    let sam = who("sam");
    let d = w.handed(&sam, "Dark mode", three());
    let why = |d: &Value, more: Value| w.why(&sam, "proposals.answer", of(d, with(json!({"version": 1, "answer": "accept"}), more)));
    assert_eq!(why(&d, json!({})), "proposals.needs_choice");
    assert_eq!(why(&d, json!({"choice": "z"})), "proposals.no_choice");
    let d = w.answer(&d, "accept", json!({"choice": "b"}));
    assert_eq!((&d["state"], &d["answered"]["choice"], &d["answered"]["version"]), (&json!("accepted"), &json!("b"), &json!(1)));
    let plain = w.handed(&sam, "Plain", json!({}));
    assert_eq!(why(&plain, json!({"choice": "b"})), "proposals.no_choice");
}
#[test]
fn asking_for_changes_needs_words_and_makes_a_draft() {
    let w = World::new();
    let sam = who("sam");
    let d = w.handed(&sam, "Dark mode", json!({}));
    assert_eq!(w.why(&sam, "proposals.answer", of(&d, json!({"version": 1, "answer": "changes", "said": "  "}))), "proposals.needs_words");
    let d = w.answer(&d, "changes", json!({"said": "What does it cost?"}));
    assert_eq!((&d["state"], &d["asked"], &d["waiting"]), (&json!("draft"), &json!("What does it cost?"), &Value::Null));
    let d = w.change(&sam, &d, json!({"text": "One day."}));
    assert_eq!(d["asked"], "What does it cost?");
    assert_eq!(w.hand_in(&sam, &d)["asked"], Value::Null);
}
#[test]
fn looking_again_keeps_the_old_answer() {
    let w = World::new();
    let sam = who("sam");
    let d = w.handed(&sam, "Dark mode", three());
    let d = w.answer(&d, "no", json!({"said": "Too expensive"}));
    let d = w.call(&sam, "proposals.reopen", of(&d, json!({})));
    assert_eq!((&d["state"], &d["waiting"]), (&json!("waiting"), &json!(1)));
    let all = || w.call(&sam, "proposals.answers", of(&d, json!({})))["answers"].as_array().unwrap().clone();
    assert_eq!((all().len(), &all()[0]["said"]), (1, &json!("Too expensive")));
    w.answer(&d, "accept", json!({"choice": "a"}));
    assert_eq!((all().len(), &all()[0]["choice_name"], &all()[1]["answer"]), (2, &json!("Only the report page"), &json!("no")));
    let draft = w.write(&sam, "New", json!({}));
    assert_eq!(w.why(&sam, "proposals.reopen", of(&draft, json!({}))), "proposals.not_answered");
}
#[test]
fn two_answers_at_once_leave_one() {
    let w = World::new();
    let d = w.handed(&who("sam"), "Dark mode", json!({}));
    w.answer(&d, "accept", json!({}));
    assert_eq!(w.why(&who("kim"), "proposals.answer", of(&d, json!({"version": 1, "answer": "no"}))), "proposals.not_waiting");
    assert_eq!(w.get(&d, json!({}))["state"], "accepted");
}
#[test]
fn a_product_may_let_anyone_answer() {
    let w = World::new();
    w.1.anyone.store(true, SeqCst);
    let d = w.handed(&who("sam"), "Dark mode", json!({}));
    assert_eq!(w.call(&others()[0], "proposals.answer", of(&d, json!({"version": 1, "answer": "accept"})))["state"], "accepted");
}

#[test]
fn a_search_finds_by_every_word_and_says_the_state() {
    let w = World::new();
    let sam = who("sam");
    w.answer(&w.handed(&sam, "Dark mode", json!({"text": "For the İstanbul office"})), "no", json!({}));
    w.write(&sam, "Import", json!({"text": "dark things"}));
    let find = |q: &str| w.call(&sam, "proposals.search", json!({"project": "shop", "words": q}))["found"].as_array().unwrap().clone();
    let got = find("DARK");
    assert_eq!((got.len(), &got[0]["title"], &got[0]["state"]), (2, &json!("Dark mode"), &json!("no")));
    assert_eq!(find("dark office").len(), 1);
    assert!(find("purple").is_empty());
}
#[test]
fn a_search_tells_words_of_a_draft_from_what_was_answered() {
    let w = World::new();
    let sam = who("sam");
    let d = w.answer(&w.handed(&sam, "New login", json!({"text": "One field."})), "accept", json!({}));
    w.call(&sam, "proposals.write", of(&d, json!({"base": d["rev"], "title": "New login", "text": "Also delete the old user table."})));
    let find = |q: &str| w.call(&sam, "proposals.search", json!({"project": "shop", "words": q}))["found"][0].clone();
    assert_eq!((&find("user table")["state"], &find("user table")["draft"]), (&json!("accepted"), &json!(true)));
    assert_eq!(find("one field")["draft"], false);
}
#[test]
fn links_are_kept_once_and_do_not_undo_what_is_being_read() {
    let w = World::new();
    let sam = who("sam");
    let d = w.write(&sam, "Dark mode", json!({}));
    let l = |n: usize| json!({"type": "some.thing", "id": n.to_string()});
    let got = w.call(&sam, "proposals.link", of(&d, json!({"add": [l(1), l(1), l(2)]})));
    assert_eq!((&got["links"], &got["rev"]), (&json!([l(1), l(2)]), &d["rev"]));
    w.call(&sam, "proposals.link", of(&d, json!({"remove": [l(1)], "add": (3..=21).map(l).collect::<Vec<_>>()})));
    assert_eq!(w.why(&sam, "proposals.link", of(&d, json!({"add": [l(22)]}))), "proposals.many_links");
}
#[test]
fn removing_takes_versions_and_answers_with_it() {
    let w = World::new();
    let sam = who("sam");
    let d = w.answer(&w.handed(&sam, "Dark mode", json!({})), "no", json!({}));
    w.call(&sam, "proposals.remove", of(&d, json!({})));
    assert!(w.list().is_empty());
    assert_eq!(w.why(&sam, "proposals.get", of(&d, json!({}))), "proposals.none");
    // nothing of it is left to clear, and its number is not given again
    assert_eq!(w.write(&sam, "Next", json!({}))["number"], 2);
    w.1.gone.store(true, SeqCst);
    assert_eq!(w.call(&sam, "proposals.project_gone", json!({"project": "shop"})), json!({"removed": 1, "versions": 0, "answers": 0}));
}
#[test]
fn a_deleted_project_leaves_nothing_and_a_living_one_is_refused() {
    let w = World::new();
    let sam = who("sam");
    w.answer(&w.handed(&sam, "Dark mode", json!({})), "no", json!({}));
    assert_eq!(w.why(&sam, "proposals.project_gone", json!({"project": "shop"})), "proposals.project_exists");
    w.1.gone.store(true, SeqCst);
    assert_eq!(w.call(&sam, "proposals.project_gone", json!({"project": "shop"})), json!({"removed": 1, "versions": 1, "answers": 1}));
    w.1.gone.store(false, SeqCst);
    assert!(w.list().is_empty());
}
#[test]
fn nobody_clears_away_the_proposals_of_a_project_that_is_not_theirs() {
    let w = World::new();
    let d = w.call(&who("kim"), "proposals.write", json!({"project": "film", "title": "T", "text": "x"}));
    assert_eq!(w.call(&who("sam"), "proposals.project_gone", json!({"project": "film"}))["removed"], 0);
    w.call(&who("kim"), "proposals.get", json!({"project": "film", "id": d["id"]}));
}
#[test]
fn everything_can_be_taken_out_also_while_off() {
    let w = World::new();
    let sam = who("sam");
    w.answer(&w.handed(&sam, "Dark mode", three()), "accept", json!({"choice": "b"}));
    for n in 0..24 {
        w.write(&sam, &format!("Idea {n}"), json!({}));
    }
    w.1.off.store(true, SeqCst);
    let one = w.call(&sam, "proposals.export", json!({"project": "shop"}));
    let two = w.call(&sam, "proposals.export", json!({"project": "shop", "after": one["next"]}));
    let all: Vec<&Value> = [&one, &two].iter().flat_map(|p| p["proposals"].as_array().unwrap()).collect();
    assert_eq!((all.len(), &two["next"]), (25, &Value::Null));
    assert_eq!((&all[0]["text"], &all[0]["choices"][1]["id"], &all[0]["answers"][0]["choice_name"]), (&json!("Because it is good."), &json!("b"), &json!("All pages")));
}
#[test]
fn what_is_taken_out_says_which_version_it_shows() {
    let w = World::new();
    let sam = who("sam");
    let d = w.answer(&w.handed(&sam, "Dark mode", json!({})), "accept", json!({}));
    let out = |n: usize| w.call(&sam, "proposals.export", json!({"project": "shop"}))["proposals"][n].clone();
    assert_eq!((&out(0)["version"], &out(0)["answers"][0]["version"]), (&json!(1), &json!(1)));
    let d = w.call(&sam, "proposals.write", of(&d, json!({"base": d["rev"], "title": "Dark mode", "text": "Another way."})));
    w.call(&sam, "proposals.hand_in", of(&d, json!({"rev": d["rev"]})));
    assert_eq!((&out(0)["version"], &out(0)["answers"][0]["version"]), (&json!(2), &json!(1)));
    // changes were asked for: its draft is still those words, until it is rewritten
    let d = w.answer(&w.handed(&sam, "Import", json!({})), "changes", json!({"said": "Shorter"}));
    assert_eq!(out(1)["version"], 1);
    w.call(&sam, "proposals.write", of(&d, json!({"base": d["rev"], "title": "Import", "text": "Short."})));
    assert_eq!(out(1)["version"], Value::Null);
}
#[test]
fn events_name_the_proposal_and_never_say_what_is_in_it() {
    let w = World::new();
    let sam = who("sam");
    let d = w.handed(&sam, "Secret title", json!({}));
    let d = w.answer(&d, "no", json!({"said": "Secret reason"}));
    let d = w.call(&sam, "proposals.reopen", of(&d, json!({})));
    let d = w.call(&sam, "proposals.take_back", of(&d, json!({"version": 1})));
    w.call(&sam, "proposals.remove", of(&d, json!({})));
    let heard = w.told();
    let kinds: Vec<&str> = heard.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(kinds, ["proposals.handed_in", "proposals.answered", "proposals.reopened", "proposals.taken_back", "proposals.removed"]);
    assert_eq!(heard[1].1, json!({"project": "shop", "proposal": d["id"], "version": 1, "answer": "no"}));
    assert!(!format!("{heard:?}").contains("Secret"));
}
#[test]
fn who_may_see_a_proposal_is_asked_of_its_project() {
    let w = World::new();
    let d = w.call(&who("kim"), "proposals.write", json!({"project": "film", "title": "T", "text": "x"}));
    let may = |n: &str| w.ask(&who(n), "access.may", json!({"items": [{"type": "proposals.proposal", "id": d["id"]}]}));
    assert!(format!("{:?}", may("kim")).contains("manage"));
    assert!(!format!("{:?}", may("sam")).contains("see"));
}
