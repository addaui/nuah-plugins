// SPDX-License-Identifier: Apache-2.0
//! A question to a model beside the real limits: what is wanted and cannot answer stops it before it leaves.
#[path = "../../nuah-spending/tests/states/mod.rs"]
mod states;
use nuah_adapters::SecretsFile;
use nuah_ai_accounts::AiAccounts;
use nuah_kernel::*;
use serde_json::{json, Value};
use states::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Service(Arc<AtomicUsize>);
impl Net for Service {
    fn name(&self) -> &str {
        "stand-in"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let body = match r.url.ends_with("/models") {
            true => json!({"data": [{"id": "small"}]}),
            false => json!({"choices": [{"message": {"content": "Hello"}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 1000, "completion_tokens": 100}}),
        };
        Ok(NetResponse { status: 200, url: r.url.clone(), headers: vec![], body: body.to_string().into_bytes(), truncated: false })
    }
}
impl Plugin for Service {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/service", "version": "1", "fills": "net"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Net(Arc::new(self.clone()))))
    }
}

/// On an account everybody shares, or on Ada's own.
fn product(shared: bool) -> Product {
    static N: AtomicUsize = AtomicUsize::new(0);
    let file = std::env::temp_dir().join(format!("ai-limits-{}-{}.key", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let service = Service::default();
    let model = Arc::new(Mutex::new(String::new()));
    let made = model.clone();
    Product {
        plugins: vec![Arc::new(service.clone()), Arc::new(SecretsFile), Arc::new(AiAccounts)],
        settings: vec![("@nuah/secrets-file", json!({"key_file": file}))],
        prepare: Box::new(move |c| {
            let who = if shared { "root" } else { "ada" };
            let id = call(c, who, "aiaccounts.connect", json!({"vendor": "compatible", "title": "Work", "shared": shared, "fields": {"address": "https://ai.example/v1", "key": "made-up-key-0001"}})).unwrap()["id"].clone();
            call(c, who, "aiaccounts.choose", json!({"id": id, "models": [{"model": "small", "price": {"input": 2.0, "output": 10.0, "currency": "USD"}}]})).unwrap();
            *made.lock().unwrap() = format!("{}:small", id.as_str().unwrap());
        }),
        spend: Box::new(move |c| call(c, "ada", "aiaccounts.ask", json!({"model": *model.lock().unwrap(), "messages": [{"role": "user", "content": "Hi"}]}))),
        asked: Box::new(move || service.0.load(Ordering::SeqCst)),
    }
}

#[test]
fn a_limit_holds_beside_the_real_budgets() {
    for shared in [true, false] {
        a_real_limit_holds("aiaccounts", || product(shared), |e| assert!(e.reason.as_deref() == Some("aiaccounts.budget") && e.params["reason"].is_string(), "{e:?}"));
    }
}
#[test]
fn only_limits_somebody_wants_stop_a_question() {
    for shared in [true, false] {
        only_wanted_limits_stop_the_work("aiaccounts", || product(shared));
    }
}
