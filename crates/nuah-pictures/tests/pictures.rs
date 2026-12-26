// SPDX-License-Identifier: Apache-2.0
//! Making a picture with no studio, no files and no chat: which makers there are, what may be asked, and what is refused before it costs.
mod common;
use common::*;
use nuah_kernel::*;
use nuah_pictures::Pictures;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn small(maker: &Maker, more: Vec<Arc<dyn Plugin>>) -> World {
    let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(Pictures), Arc::new(maker.clone())];
    all.extend(more);
    World::of(all, &[])
}

#[test]
fn a_person_makes_a_picture_and_edits_it() {
    let m = Maker::default();
    let w = small(&m, vec![]);
    let made = w.ok("ada", "pictures.make", json!({"prompt": " a lighthouse "}));
    assert_eq!(made["pictures"], json!([picture(1)]));
    assert_eq!(made["cost"], json!({"amount": 0.04, "currency": "USD"}));
    assert_eq!(made["model"], "fake/lab/one", "with no model named, the first one there is, and it is said which");
    w.ok("ada", "pictures.make", json!({"prompt": "at night", "model": "fake/lab/one", "size": "1024x1024", "count": 2, "from": made["pictures"]}));
    assert_eq!(m.asked.lock().unwrap()[1], json!({"model": "lab/one", "prompt": "at night", "size": "1024x1024", "count": 2, "from": [picture(1)]}));
}

#[test]
fn alone_it_starts_and_says_there_is_nobody_to_make_one() {
    let w = World::of(vec![Arc::new(Pictures)], &[]);
    assert_eq!(w.ok("ada", "pictures.models", json!({})), json!({"models": [], "missing": [], "chosen": null}));
    assert_eq!(why(w.call("ada", "pictures.make", json!({"prompt": "a cat"}))), "pictures.no_model");
}

#[test]
fn what_a_model_does_not_offer_is_refused_before_it_is_asked() {
    let m = Maker::default();
    let w = small(&m, vec![]);
    let ask = |more: Value| {
        let mut i = json!({"prompt": "x", "model": "fake/lab/one"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let e = w.call("ada", "pictures.make", i).unwrap_err();
        assert_eq!(e.params["charged"], json!(false), "{e:?}");
        e.reason.unwrap()
    };
    assert_eq!(ask(json!({"model": "fake/none"})), "pictures.no_model");
    assert_eq!(ask(json!({"model": "gone/lab/one"})), "pictures.no_model");
    assert_eq!(ask(json!({"size": "9x9"})), "pictures.not_offered");
    assert_eq!(ask(json!({"from": [picture(1), picture(2), picture(3)]})), "pictures.not_offered");
    assert_eq!(ask(json!({"from": [{"mime": "image/png", "data": b64(b"<svg onload=x>")}]})), "pictures.not_a_picture");
    assert_eq!(ask(json!({"prompt": "   "})), "pictures.no_words");
    assert_eq!(m.calls(), 0);
}

#[test]
fn who_may_not_use_pictures_is_refused() {
    let m = Maker::default();
    let w = small(&m, vec![]);
    let e = w.core.call_as(&Identity::new("guest", "guest", &["visitor"]), "pictures.make", json!({"prompt": "x"}), None).map(|_| ()).unwrap_err();
    assert_eq!((e.category, m.calls()), (Category::Denied, 0));
}

#[test]
fn a_budget_that_says_no_or_cannot_tell_stops_the_call() {
    let (m, u) = (Maker::default(), Usage::default());
    let b = Budgets(Arc::new(Mutex::new(Some(false))));
    let w = small(&m, vec![Arc::new(b.clone()), Arc::new(u.clone())]);
    let e = w.call("ada", "pictures.make", json!({"prompt": "x"})).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["why"]), (Some("pictures.over_budget"), &json!("this month is spent")));
    *b.0.lock().unwrap() = None;
    let e = w.call("ada", "pictures.make", json!({"prompt": "x"})).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["charged"]), (Some("pictures.budget_unknown"), &json!(false)), "not a no");
    assert_eq!((m.calls(), u.0.lock().unwrap().len()), (0, 0));
    *b.0.lock().unwrap() = Some(true);
    w.ok("ada", "pictures.make", json!({"prompt": "x"}));
}

#[test]
fn what_was_paid_is_counted_for_the_person_also_when_nothing_came_of_it() {
    let (m, u) = (Maker::default(), Usage::default());
    let w = small(&m, vec![Arc::new(u.clone())]);
    w.ok("ada", "pictures.make", json!({"prompt": "x"}));
    m.next(Ok(json!({"pictures": [{"mime": "image/png", "data": b64(b"<html>")}], "cost": {"amount": 1.5, "currency": "USD"}})));
    let e = w.call("ada", "pictures.make", json!({"prompt": "x"})).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["charged"], &e.params["cost"]["amount"]), (Some("pictures.not_a_picture"), &json!(true), &json!(1.5)));
    m.next(Err(Error::reason(Category::Invalid, "fake.busy", "come back later").with_params(json!({"charged": false}))));
    assert_eq!(why(w.call("ada", "pictures.make", json!({"prompt": "x"}))), "fake.busy");
    let kept = u.0.lock().unwrap().clone();
    assert_eq!(kept.len(), 2, "what cost nothing is not counted");
    assert_eq!(kept[0], json!({"source": "pictures", "what": "picture", "detail": LAB, "units": {"pictures": 1}, "cost": {"amount": 0.04, "currency": "USD"}, "ok": true, "shared": false, "by": "ada"}));
    assert_eq!((&kept[1]["ok"], &kept[1]["cost"]["amount"]), (&json!(false), &json!(1.5)));
}

#[test]
fn a_maker_that_fails_without_saying_so_may_have_been_paid() {
    let m = Maker::default();
    let w = small(&m, vec![]);
    m.next(Err(Error::internal("lost the line")));
    assert_eq!(w.call("ada", "pictures.make", json!({"prompt": "x"})).unwrap_err().params["charged"], "unknown");
}

#[test]
fn of_several_pictures_the_good_ones_arrive() {
    let m = Maker::default();
    let w = small(&m, vec![]);
    m.next(Ok(json!({"pictures": [picture(1), {"mime": "image/png", "data": b64(b"nope")}, {"mime": "text/html", "data": b64(&png(2))}]})));
    let r = w.ok("ada", "pictures.make", json!({"prompt": "x", "count": 3}));
    assert_eq!(r["pictures"], json!([picture(1), picture(2)]), "what it is comes from its bytes, not from what it is called");
    assert_eq!(r["left_out"][0]["reason"], "pictures.not_a_picture");
}

const LAB: &str = "fake/lab/one";
/// A model with something to choose.
fn rich() -> Value {
    json!([{"id": "lab/one", "sizes": ["1024x1024"], "max_count": 8, "max_from": 2, "mask": true, "marks": true,
        "options": {"shape": {"values": ["1:1", "16:9"]}, "quality": {"values": ["low", "high"]}, "seed": {"min": 0, "max": 99}, "broken": {"about": "nothing"}}}])
}

#[test]
fn a_model_says_what_can_be_chosen_and_the_maker_gets_what_was() {
    let m = Maker::default();
    *m.models.lock().unwrap() = Some(rich());
    let w = small(&m, vec![]);
    let l = w.ok("ada", "pictures.models", json!({}));
    assert_eq!((&l["models"][0]["options"]["shape"]["values"], &l["models"][0]["mask"], &l["models"][0]["shared"]), (&json!(["1:1", "16:9"]), &json!(true), &json!(false)));
    assert!(l["models"][0]["options"]["broken"].is_null(), "an option nobody can choose from is not offered");
    w.ok("ada", "pictures.make", json!({"prompt": "x", "options": {"shape": "16:9", "seed": 7}, "from": [picture(1)], "mask": picture(2), "marks": picture(3)}));
    assert_eq!(m.asked.lock().unwrap()[0], json!({"model": "lab/one", "prompt": "x", "count": 1, "options": {"shape": "16:9", "seed": 7}, "from": [picture(1)], "mask": picture(2), "marks": picture(3)}));
    for (more, what) in [(json!({"shape": "2:1"}), "shape"), (json!({"seed": 100}), "seed"), (json!({"seed": "7"}), "seed"), (json!({"broken": "x"}), "broken"), (json!({"mood": "dark"}), "mood")] {
        let e = w.call("ada", "pictures.make", json!({"prompt": "x", "options": more})).unwrap_err();
        assert_eq!((e.reason.as_deref(), &e.params["what"], &e.params["charged"]), (Some("pictures.not_offered"), &json!(what), &json!(false)));
    }
    assert_eq!(m.calls(), 1);
}

#[test]
fn a_mask_needs_its_picture_and_a_model_that_takes_one() {
    let m = Maker::default();
    let w = small(&m, vec![]);
    let e = w.call("ada", "pictures.make", json!({"prompt": "x", "from": [picture(1)], "mask": picture(2)})).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["what"]), (Some("pictures.not_offered"), &json!("mask")));
    *m.models.lock().unwrap() = Some(rich());
    assert_eq!(why(w.call("ada", "pictures.make", json!({"prompt": "x", "mask": picture(2)}))), "pictures.no_picture");
    let jpeg = json!({"mime": "image/png", "data": b64(&[0xFF, 0xD8, 0xFF, 1])});
    assert_eq!(why(w.call("ada", "pictures.make", json!({"prompt": "x", "from": [picture(1)], "mask": jpeg}))), "pictures.not_a_picture", "only a PNG can be see-through");
    assert_eq!(m.calls(), 0);
}

#[test]
fn a_persons_own_choice_comes_before_the_administrators_and_one_that_is_gone_is_said() {
    let m = Maker::default();
    let two = || Some(json!([{"id": "a"}, {"id": "b"}, {"id": "c"}]));
    *m.models.lock().unwrap() = two();
    let w = World::of(vec![Arc::new(Pictures), Arc::new(m.clone()), Arc::new(nuah_prefs::Prefs)], &[("@nuah/pictures", json!({"model": "fake/b"}))]);
    let used = |n: &str, i: Value| w.ok(n, "pictures.make", i)["model"].clone();
    assert_eq!(used("ada", json!({"prompt": "x"})), "fake/b");
    w.ok("ada", "prefs.set", json!({"pictures.model": "fake/c"}));
    assert_eq!((used("ada", json!({"prompt": "x"})), used("sam", json!({"prompt": "x"}))), (json!("fake/c"), json!("fake/b")), "a choice is one person's own");
    assert_eq!(used("ada", json!({"prompt": "x", "model": "fake/a"})), "fake/a");
    assert_eq!(w.ok("ada", "pictures.models", json!({}))["chosen"], "fake/c");
    *m.models.lock().unwrap() = Some(json!([{"id": "a"}, {"id": "b"}]));
    let e = w.call("ada", "pictures.make", json!({"prompt": "x"})).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["model"], m.calls()), (Some("pictures.gone"), &json!("fake/c"), 4), "no other is paid for in its place");
    assert_eq!(w.ok("ada", "pictures.models", json!({}))["chosen"], Value::Null);
}

/// A maker of any shape, that answers with one model.
struct Shape(&'static str, Value, &'static [&'static str]);
impl Plugin for Shape {
    fn manifest(&self) -> Manifest {
        let ns = self.0;
        let op = |p: &str| json!({"kind": "outbound", "permission": format!("{ns}.{p}"), "input": {"type": "object"}, "output": {"type": "object"}});
        let mut data = json!({"id": ns, "title": {"en": ns}, "models_op": format!("{ns}.models"), "make_op": format!("{ns}.make")});
        data.as_object_mut().unwrap().extend(self.1.as_object().unwrap().clone());
        serde_json::from_value(json!({"id": format!("@test/{ns}"), "version": "1.0.0", "namespaces": [ns], "requires": {"extension_points": ["pictures.maker@^1"]},
            "permissions": {format!("{ns}.use"): {"default": ["member"]}, format!("{ns}.closed"): {"default": self.2}},
            "provides": [{"extension_point": "pictures.maker", "operations": [format!("{ns}.models"), format!("{ns}.make"), format!("{ns}.pass")], "data": data}],
            "operations": {format!("{ns}.models"): op("use"), format!("{ns}.make"): op(if self.1["runs_as"] == "plugin" { "closed" } else { "use" }), format!("{ns}.pass"): op("closed")}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("pictures.maker", |_, _| Ok(json!({})));
        b.outbound(&format!("{}.models", self.0), |_, _| Ok(json!({"models": [{"id": "m"}]})));
        b.outbound(&format!("{}.make", self.0), |_, _| Ok(json!({"pictures": [picture(1)]})));
        b.outbound(&format!("{}.pass", self.0), |_, _| Ok(json!({})));
    }
}

#[test]
fn a_maker_that_is_open_to_the_person_is_not_used() {
    const US: &[&str] = &["plugin:@nuah/pictures"];
    let left = |shapes: Vec<Shape>| {
        let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(Pictures)];
        all.extend(shapes.into_iter().map(|s| Arc::new(s) as Arc<dyn Plugin>));
        let w = World::of(all, &[]);
        let l = w.ok("ada", "pictures.models", json!({}));
        let why: Vec<String> = l["missing"].as_array().unwrap().iter().map(|m| m["why"].as_str().unwrap().into()).collect();
        (l["models"].as_array().unwrap().len(), why, w)
    };
    let (n, why_, w) = left(vec![Shape("plain", json!({}), US)]);
    assert_eq!((n, why_), (0, vec!["open".to_string()]), "no pass is asked for");
    assert_eq!(why(w.call("ada", "pictures.make", json!({"prompt": "x", "model": "plain/m"}))), "pictures.no_model");
    assert_eq!(left(vec![Shape("loose", json!({"pass_op": "loose.pass"}), &["member"])]).1, ["open"], "the person can give a pass to themselves");
    assert_eq!(left(vec![Shape("wide", json!({"runs_as": "plugin"}), &["member", "plugin:@nuah/pictures"])]).1, ["open"]);
    assert_eq!(left(vec![Shape("mine", json!({"pass_op": "yours.pass"}), US), Shape("yours", json!({"pass_op": "yours.pass"}), US)]).1, ["open"], "a pass of somebody else");
    assert_eq!(left(vec![Shape("one", json!({"id": "x", "pass_op": "one.pass"}), US), Shape("two", json!({"id": "x", "pass_op": "two.pass"}), US)]).1, ["two_of_one_name", "two_of_one_name"]);
    let (n, _, w) = left(vec![Shape("good", json!({"pass_op": "good.pass"}), US)]);
    assert_eq!(n, 1);
    let e = w.call("ada", "pictures.make", json!({"prompt": "x"})).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["charged"]), (Some("pictures.no_pass"), &json!(false)), "it gave none, so it is not asked");
}

#[test]
fn with_two_makers_somebody_chooses() {
    const US: &[&str] = &["plugin:@nuah/pictures"];
    let m = Maker::default();
    let w = small(&m, vec![Arc::new(Shape("good", json!({"pass_op": "good.pass"}), US))]);
    let e = w.call("ada", "pictures.make", json!({"prompt": "x"})).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["charged"], m.calls()), (Some("pictures.choose"), &json!(false), 0));
    w.ok("ada", "pictures.make", json!({"prompt": "x", "model": LAB}));
}
