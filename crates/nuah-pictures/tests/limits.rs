// SPDX-License-Identifier: Apache-2.0
//! Pictures beside the real limits: what is wanted and cannot answer stops the picture before anything leaves.
mod common;
#[path = "../../nuah-spending/tests/states/mod.rs"]
mod states;
use common::{b64, png, vendor_settings, Maker, Web};
use nuah_pictures::{Pictures, PicturesVendor};
use serde_json::json;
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
