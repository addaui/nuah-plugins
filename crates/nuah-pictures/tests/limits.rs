// SPDX-License-Identifier: Apache-2.0
//! Pictures beside the real limits: what is wanted and cannot answer stops the picture before anything leaves.
mod common;
#[path = "../../nuah-spending/tests/states/mod.rs"]
mod states;
use common::{b64, png, vendor_settings, Maker, Web, World};
use nuah_usage::{Budgets, Usage};
use nuah_pictures::{Pictures, PicturesVendor};
use serde_json::{json, Value};
use states::*;
use std::sync::{Arc, Mutex};

fn product() -> Product {
    answers(200)
}
fn answers(status: u16) -> Product {
    let web = Web::default();
    web.put("https://vendor.test/v1/images/generations", status, json!({"data": [{"b64_json": b64(&png(1))}]}).to_string().into_bytes());
    Product {
        plugins: vec![Arc::new(web.clone()), Arc::new(Pictures), Arc::new(PicturesVendor::default())],
        settings: vec![("@nuah/pictures-vendor", vendor_settings("https://vendor.test/v1"))],
        prepare: Box::new(|_| ()),
        spend: Box::new(|c| call(c, "ada", "pictures.make", json!({"prompt": "a lighthouse", "model": "vendor/draw-1"}))),
        asked: Box::new(move || web.urls().len()),
    }
}

#[test]
fn a_limit_holds_beside_the_real_budgets() {
    a_real_limit_holds("pictures", product, |e| {
        assert_eq!((e.reason.as_deref(), &e.params["charged"]), (Some("pictures.over_budget"), &json!(false)));
        assert!(e.params["why"].is_string(), "{e:?}");
    });
}
#[test]
fn only_limits_somebody_wants_stop_a_picture() {
    only_wanted_limits_stop_the_work("pictures", product);
}

/// Asking a maker for its models may already leave the house.
#[test]
fn the_maker_is_not_even_asked_for_its_models() {
    let listed = Arc::new(Mutex::new(0));
    let maker = Maker { listed: listed.clone(), ..Default::default() };
    let w = common::World::of(vec![Arc::new(Pictures), Arc::new(maker), Arc::new(common::Budgets(Arc::new(Mutex::new(None))))], &[]);
    let e = w.call("ada", "pictures.make", json!({"prompt": "x"})).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["charged"]), (Some("pictures.budget_unknown"), &json!(false)));
    assert_eq!(*listed.lock().unwrap(), 0);
}

#[test]
fn of_two_pictures_at_once_with_money_for_one_one_is_made() {
    two_at_once_with_money_for_one("pictures", 2.0, product, |e| assert_eq!((e.reason.as_deref(), &e.params["charged"]), (Some("pictures.over_budget"), &json!(false))));
}
#[test]
fn a_picture_nobody_knows_the_end_of_counts_in_full_and_a_refused_one_not_at_all() {
    an_unknown_end_counts_in_full("pictures", 2.0, || answers(502));
    a_clear_refusal_costs_nothing("pictures", 2.0, || answers(429));
}
/// A price is for one picture.
#[test]
fn three_pictures_need_money_for_three() {
    let mut p = product();
    p.spend = Box::new(|c| call(c, "ada", "pictures.make", json!({"prompt": "a lighthouse", "count": 3})));
    let p = Mutex::new(Some(p));
    a_call_that_is_too_dear_sends_nothing("pictures", 2.0, || p.lock().unwrap().take().unwrap());
}

fn conn(id: &str) -> Value {
    json!({"type": "lab.connection", "id": id})
}
/// Two connections of one maker, which says what a picture of each costs, and one that is free.
fn two_connections() -> (World, Maker) {
    let maker = Maker::default();
    let usd = |n: f64| json!({"amount": n, "currency": "USD"});
    *maker.models.lock().unwrap() = Some(json!([{"id": "a/draw", "name": "A", "max_count": 4, "account": conn("a"), "price": usd(2.0)}, {"id": "b/draw", "name": "B", "account": conn("b"), "price": usd(2.0)},
        {"id": "b/gift", "name": "G", "account": conn("b"), "free": true}, {"id": "b/odd", "name": "O", "account": conn("b"), "price": usd(0.0)}]));
    let w = World::of(vec![Arc::new(Pictures), Arc::new(maker.clone()), Arc::new(Usage), Arc::new(Budgets)], &[]);
    (w, maker)
}
fn draw(w: &World, model: &str, count: u64) -> nuah_kernel::Result<Value> {
    w.call("ada", "pictures.make", json!({"prompt": "x", "model": format!("fake/{model}"), "count": count}))
}
/// Whatever is spent on this connection, pictures or not.
fn limit(w: &World, on: &str, amount: f64) {
    call(&w.core, "root", "budgets.set", json!({"item": conn(on), "period": "month", "amount": amount, "currency": "USD", "stop": true})).unwrap();
}

#[test]
fn of_two_at_once_on_one_connection_with_money_for_one_one_is_made() {
    for _ in 0..5 {
        let (w, maker) = two_connections();
        *maker.cost.lock().unwrap() = Some(2.0);
        limit(&w, "a", 3.0);
        let line = std::sync::Barrier::new(2);
        let ends: Vec<_> = std::thread::scope(|s| {
            let all: Vec<_> = (0..2).map(|_| s.spawn(|| { line.wait(); draw(&w, "a/draw", 1) })).collect();
            all.into_iter().map(|t| t.join().unwrap()).collect()
        });
        let no: Vec<_> = ends.iter().filter_map(|e| e.as_ref().err()).collect();
        assert_eq!((no.len(), maker.calls()), (1, 1), "{ends:?}");
        assert_eq!((no[0].reason.as_deref(), &no[0].params["charged"]), (Some("pictures.over_budget"), &json!(false)));
    }
}

#[test]
fn a_limit_on_one_connection_counts_its_pictures_and_leaves_the_other_alone() {
    let (w, maker) = two_connections();
    limit(&w, "a", 3.0);
    // nobody knows how it ended: the price the maker named goes on counting, and there is not enough for a second
    maker.next(Err(nuah_kernel::Error::internal("lost the line")));
    draw(&w, "a/draw", 1).unwrap_err();
    let e = draw(&w, "a/draw", 1).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["charged"], maker.calls()), (Some("pictures.over_budget"), &json!(false), 1));
    draw(&w, "b/draw", 1).unwrap();
    let used = w.ok("ada", "usage.list", json!({"from": 0, "to": 9_000_000_000_000i64}))["records"].clone();
    let mut items: Vec<Value> = used.as_array().unwrap().iter().map(|r| json!([r["item"], r["what"], r["detail"], r["cost"]["amount"], r["estimated"]])).collect();
    items.sort_by_key(|i| i[0]["id"].to_string());
    assert_eq!(items, [json!([conn("a"), "picture", "fake/a/draw", 2.0, true]), json!([conn("b"), "picture", "fake/b/draw", 0.04, null])]);
}

#[test]
fn the_price_is_for_one_picture_and_the_one_that_was_chosen() {
    let (w, maker) = two_connections();
    limit(&w, "a", 5.0);
    limit(&w, "b", 1.0);
    assert_eq!(draw(&w, "a/draw", 3).unwrap_err().params["charged"], false, "three are six");
    draw(&w, "a/draw", 2).unwrap();
    draw(&w, "b/draw", 1).unwrap_err();
    // free as its maker says it is meant; nothing without that word is a price nobody knows
    draw(&w, "b/gift", 1).unwrap();
    // each maker can show its reservation to who makes the paid call, a free one too
    let orders = maker.asked.lock().unwrap().clone();
    assert!(orders.iter().all(|o| o["hold"].is_string()), "{orders:?}");
    let e = draw(&w, "b/odd", 1).unwrap_err();
    assert!(e.params["why"].as_str().unwrap().contains("nobody knows what it costs"), "{e:?}");
    assert_eq!(maker.calls(), 2);
    // where the maker does not know, an administrator can price one model
    call(&w.core, "root", "budgets.price.set", json!({"source": "pictures", "what": "fake/b/odd", "cost": {"amount": 0.5, "currency": "USD"}})).unwrap();
    draw(&w, "b/odd", 1).unwrap();
    assert!(draw(&w, "b/draw", 1).is_err(), "and only that one");
}

/// Which connection a model spends is for the limits, not for a list of models.
#[test]
fn the_list_of_models_does_not_name_the_account() {
    let (w, _) = two_connections();
    let told = w.ok("ada", "pictures.models", json!({}))["models"].clone();
    assert_eq!(told[0], json!({"id": "fake/a/draw", "name": "A", "maker": "fake", "shared": false, "max_count": 4}));
}

/// Free is free, whatever a limit on pictures has left; and nothing else gets past it that way.
#[test]
fn a_used_up_limit_on_pictures_stops_all_but_the_free_ones() {
    let (w, maker) = two_connections();
    call(&w.core, "root", "budgets.set", json!({"source": "pictures", "what": "picture", "period": "month", "amount": 1, "currency": "USD", "stop": true})).unwrap();
    call(&w.core, "ada", "usage.record", json!({"source": "pictures", "what": "picture", "units": {}, "cost": {"amount": 1, "currency": "USD"}})).unwrap();
    draw(&w, "b/gift", 1).unwrap();
    assert_eq!(maker.calls(), 1);
    // a price, a price of nothing nobody meant, and a model that is not there: each hears of the limit, and nothing is made
    for model in ["a/draw", "b/draw", "b/odd", "b/none"] {
        let e = draw(&w, model, 1).unwrap_err();
        assert_eq!((e.reason.as_deref(), &e.params["charged"]), (Some("pictures.over_budget"), &json!(false)), "{model}");
        assert!(e.params["why"].as_str().unwrap().contains("is used up"), "{e:?}");
    }
    assert_eq!(maker.calls(), 1);
    // what a free one cannot do it still cannot do
    assert_eq!(draw(&w, "b/gift", 3).unwrap_err().reason.as_deref(), Some("pictures.not_offered"));
}
