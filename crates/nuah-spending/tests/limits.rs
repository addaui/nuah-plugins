// SPDX-License-Identifier: Apache-2.0
//! The question by itself, asked by the smallest plugin that spends.
mod states;
use nuah_kernel::*;
use nuah_spending::Limits;
use serde_json::json;
use states::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Clone, Default)]
struct Shop(Arc<AtomicUsize>);
impl Plugin for Shop {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/shop", "version": "1.0.0", "namespaces": ["shop"], "imports": {"budgets": nuah_spending::import()},
            "operations": {"shop.buy": {"kind": "outbound", "signed_in": true, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let sold = self.0.clone();
        b.outbound("shop.buy", move |cx, _| match nuah_spending::ask(cx, "shop", None) {
            Limits::Allow => {
                sold.fetch_add(1, Ordering::SeqCst);
                Ok(json!({}))
            }
            Limits::Refuse(why) => Err(Error::reason(Category::Denied, "shop.over", "no").with_params(json!({"why": why}))),
            Limits::Unknown => Err(nuah_spending::unknown("shop")),
        });
    }
}
fn product() -> Product {
    let shop = Shop::default();
    let sold = shop.0.clone();
    Product {
        plugins: vec![Arc::new(shop)],
        settings: vec![],
        prepare: Box::new(|_| ()),
        spend: Box::new(|c| call(c, "ada", "shop.buy", json!({}))),
        asked: Box::new(move || sold.load(Ordering::SeqCst)),
    }
}

#[test]
fn a_limit_holds_and_says_why() {
    a_real_limit_holds("shop", product, |e| assert!(e.reason.as_deref() == Some("shop.over") && e.params["why"].is_string(), "{e:?}"));
}
#[test]
fn only_limits_somebody_wants_stop_the_work() {
    only_wanted_limits_stop_the_work("shop", product);
}
