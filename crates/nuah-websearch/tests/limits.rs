// SPDX-License-Identifier: Apache-2.0
//! A paid search beside the real limits: what is wanted and cannot answer stops the question before it leaves.
#[path = "../../nuah-spending/tests/states/mod.rs"]
mod states;
use nuah_adapters::SecretsFile;
use nuah_kernel::*;
use nuah_websearch::{provider_plugins, WebSearch};
use serde_json::{json, Value};
use states::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// What the provider says one search costs.
const COST: f64 = 0.008;

/// Answers every search with one page.
#[derive(Clone)]
struct Web(Arc<AtomicUsize>, u16);
impl Net for Web {
    fn name(&self) -> &str {
        "stand-in"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let body = json!({"results": [{"title": "A", "url": "https://a.example/", "content": ""}]}).to_string().into_bytes();
        Ok(NetResponse { status: self.1, url: r.url.clone(), headers: vec![], body, truncated: false })
    }
}
impl Plugin for Web {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/web", "version": "1", "fills": "net"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Net(Arc::new(self.clone()))))
    }
}

fn product() -> Product {
    answers(200)
}
fn answers(status: u16) -> Product {
    static N: AtomicUsize = AtomicUsize::new(0);
    let file = std::env::temp_dir().join(format!("websearch-limits-{}-{}.key", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let web = Web(Default::default(), status);
    let mut plugins: Vec<Arc<dyn Plugin>> = vec![Arc::new(web.clone()), Arc::new(SecretsFile), Arc::new(WebSearch)];
    plugins.extend(provider_plugins());
    Product {
        plugins,
        settings: vec![("@nuah/secrets-file", json!({"key_file": file}))],
        prepare: Box::new(|c| {
            call(c, "root", "websearch.key", json!({"id": "tavily", "key": "tvly-made-up-key-0001"})).unwrap();
            call(c, "root", "websearch.order", json!({"ids": ["tavily"]})).unwrap();
        }),
        spend: Box::new(|c| call(c, "ada", "websearch.find", json!({"q": "tea"}))),
        asked: Box::new(move || web.0.load(Ordering::SeqCst)),
    }
}

#[test]
fn a_limit_holds_beside_the_real_budgets() {
    a_real_limit_holds("websearch", product, |e| assert_eq!(e.params["tried"][0]["reason"], "budget", "{e:?}"));
}
#[test]
fn only_limits_somebody_wants_stop_a_search() {
    only_wanted_limits_stop_the_work("websearch", product);
}
#[test]
fn of_two_searches_at_once_with_money_for_one_one_is_sent() {
    two_at_once_with_money_for_one("websearch", COST, product, |e| assert_eq!(e.params["tried"][0]["reason"], "budget"));
}
#[test]
fn a_search_nobody_knows_the_end_of_counts_in_full_and_a_refused_one_not_at_all() {
    an_unknown_end_counts_in_full("websearch", COST, || answers(504));
    a_clear_refusal_costs_nothing("websearch", COST, || answers(429));
}
