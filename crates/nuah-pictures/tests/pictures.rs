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
    assert_eq!(w.ok("ada", "pictures.models", json!({})), json!({"models": [], "missing": []}));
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
    assert_eq!(kept[0], json!({"source": "pictures", "what": "picture", "units": {"pictures": 1}, "cost": {"amount": 0.04, "currency": "USD"}, "ok": true, "by": "ada"}));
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
