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

/// How often it was asked, and how it answers a question: a status, or 0 for a line that never answers.
#[derive(Clone)]
struct Service(Arc<AtomicUsize>, u16);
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
        let list = r.url.ends_with("/models");
        if self.1 == 0 && !list {
            return Err(Error::new(Category::Unsupported, "net.unavailable", "The request could not be completed"));
        }
        Ok(NetResponse { status: if list { 200 } else { self.1 }, url: r.url.clone(), headers: vec![], body: body.to_string().into_bytes(), truncated: false })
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
    asks(shared, 200, json!({"price": {"input": 2.0, "output": 10.0, "currency": "USD"}}), json!({}))
}
/// `more` belongs to the model that is switched on, `with` to the question.
fn asks(shared: bool, status: u16, more: Value, with: Value) -> Product {
    static N: AtomicUsize = AtomicUsize::new(0);
    let file = std::env::temp_dir().join(format!("ai-limits-{}-{}.key", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let service = Service(Default::default(), status);
    let model = Arc::new(Mutex::new(String::new()));
    let made = model.clone();
    Product {
        plugins: vec![Arc::new(service.clone()), Arc::new(SecretsFile), Arc::new(AiAccounts)],
        settings: vec![("@nuah/secrets-file", json!({"key_file": file}))],
        prepare: Box::new(move |c| {
            let who = if shared { "root" } else { "ada" };
            let id = call(c, who, "aiaccounts.connect", json!({"vendor": "compatible", "title": "Work", "shared": shared, "fields": {"address": "https://ai.example/v1", "key": "made-up-key-0001"}})).unwrap()["id"].clone();
            call(c, who, "aiaccounts.choose", json!({"id": id, "models": [extended(json!({"model": "small"}), &more)]})).unwrap();
            *made.lock().unwrap() = format!("{}:small", id.as_str().unwrap());
        }),
        spend: Box::new(move |c| call(c, "ada", "aiaccounts.ask", extended(json!({"model": *model.lock().unwrap(), "messages": [{"role": "user", "content": "Hi"}]}), &with))),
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

fn extended(mut v: Value, more: &Value) -> Value {
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}
fn over(e: &Error) {
    assert_eq!(e.reason.as_deref(), Some("aiaccounts.budget"));
}
/// Nobody knows what it costs, so the price of an administrator counts.
fn unpriced(shared: bool, status: u16) -> Product {
    asks(shared, status, json!({}), json!({}))
}
#[test]
fn of_two_questions_at_once_with_money_for_one_one_is_sent() {
    for shared in [true, false] {
        two_at_once_with_money_for_one("aiaccounts", 2.0, || unpriced(shared, 200), over);
    }
}
#[test]
fn a_lost_line_counts_in_full_and_a_clear_refusal_not_at_all() {
    for shared in [true, false] {
        for status in [0, 500, 408] {
            an_unknown_end_counts_in_full("aiaccounts", 2.0, || unpriced(shared, status));
        }
        for status in [401, 429, 400] {
            a_clear_refusal_costs_nothing("aiaccounts", 2.0, || unpriced(shared, status));
        }
    }
}

/// What is kept aside for one question, read from a limit nothing fits under twice.
fn kept(more: Value, with: Value) -> f64 {
    let p = asks(true, 0, more, with);
    let c = beside_the_limits(&p);
    call(&c, "root", "budgets.set", json!({"source": "aiaccounts", "period": "month", "amount": 1000, "currency": "USD", "stop": true})).unwrap();
    let _ = (p.spend)(&c);
    call(&c, "root", "budgets.list", json!({})).unwrap()["budgets"][0]["spent"].as_f64().unwrap()
}
#[test]
fn the_most_a_question_can_cost_comes_from_the_prices_and_its_longest_answer() {
    let price = json!({"input": 2.0, "output": 10.0, "currency": "USD"});
    // a million tokens of answer cost ten dollars; what is read is little, and never nothing
    let n = kept(json!({"price": price}), json!({"max": 1_000_000}));
    assert!(n > 10.0 && n < 10.01, "{n}");
    // the size of the model bounds both, also when nobody says how long the answer may be
    let n = kept(json!({"price": price, "context": 1000}), json!({}));
    assert!(n > 0.01 && n <= 1000.0 * (10.0 + 2.5) / 1e6 + 1e-9, "{n}");
    let picture = json!({"messages": [{"role": "user", "content": [{"type": "image", "mime": "image/png", "data": "iVBORw0KGgo="}]}], "max": 1000});
    assert!((kept(json!({"price": price, "context": 100_000}), picture.clone()) - (100_000.0 * 2.5 + 1000.0 * 10.0) / 1e6).abs() < 1e-9);
    // a picture on a model nobody knows the size of, no longest answer, no price, and a price of nothing nobody meant: not known, so not sent
    for (more, with) in [(json!({"price": price}), picture), (json!({"price": price}), json!({})), (json!({}), json!({"max": 10})), (json!({"price": {"input": 0, "output": 0, "currency": "USD"}, "context": 1000}), json!({"max": 10}))] {
        let p = asks(true, 200, more.clone(), with);
        let c = beside_the_limits(&p);
        call(&c, "root", "budgets.set", json!({"source": "aiaccounts", "period": "month", "amount": 1000, "currency": "USD", "stop": true})).unwrap();
        let before = (p.asked)();
        over(&(p.spend)(&c).expect_err(&more.to_string()));
        assert_eq!((p.asked)(), before);
    }
}
#[test]
fn a_model_that_is_free_as_its_service_says_needs_no_money() {
    let free = |more: Value| asks(true, 200, more, json!({"max": 10}));
    let used_up = |p: &Product| {
        let c = beside_the_limits(p);
        call(&c, "root", "budgets.set", json!({"source": "aiaccounts", "period": "month", "amount": 1, "currency": "USD", "stop": true})).unwrap();
        call(&c, "ada", "usage.record", json!({"source": "aiaccounts", "what": "x", "units": {}, "cost": {"amount": 1, "currency": "USD"}})).unwrap();
        c
    };
    let nothing = json!({"input": 0, "output": 0, "currency": "USD"});
    let p = free(json!({"price": nothing, "free": true}));
    (p.spend)(&used_up(&p)).unwrap();
    // the word alone, beside a price that is not nothing, is worth nothing
    let p = free(json!({"price": {"input": 0, "output": 1, "currency": "USD"}, "free": true}));
    over(&(p.spend)(&used_up(&p)).unwrap_err());
}

/// The connection is named, so that a limit can be for it; nobody but its owner learns of it.
#[test]
fn a_private_account_can_have_a_limit_and_is_told_to_nobody_else() {
    let p = product(false);
    let c = beside_the_limits(&p);
    (p.spend)(&c).unwrap();
    let id = call(&c, "ada", "aiaccounts.list", json!({})).unwrap()["accounts"][0]["id"].clone();
    let time = json!({"from": 0, "to": 9_000_000_000_000i64});
    assert_eq!(call(&c, "ada", "usage.list", time.clone()).unwrap()["records"][0]["item"], json!({"type": "aiaccounts.account", "id": id}));
    for n in ["root", "sam"] {
        for (op, i) in [("usage.list", time.clone()), ("usage.summary", extended(time.clone(), &json!({"by": "what"}))), ("budgets.status", json!({})), ("aiaccounts.list", json!({}))] {
            let told = call(&c, n, op, i).unwrap().to_string();
            assert!(!told.contains(id.as_str().unwrap()), "{n} {op}: {told}");
        }
    }
    assert!(!call(&c, "root", "budgets.list", json!({})).unwrap().to_string().contains(id.as_str().unwrap()));
    assert_eq!(call(&c, "root", "budgets.unwritten", json!({})).unwrap()["unwritten"], json!([]));
    // she gave its id to who looks after limits: now it stops this account
    call(&c, "root", "budgets.set", json!({"source": "aiaccounts", "item": {"type": "aiaccounts.account", "id": id}, "period": "month", "amount": 0.01, "currency": "USD", "stop": true})).unwrap();
    over(&(p.spend)(&c).unwrap_err());
}

/// A service that writes this much and then thinks, until somebody closes the line. It tells afterwards what it took, once it knows.
#[derive(Clone)]
struct Thinks {
    says: &'static str,
    /// The name of the work, already in the header of the answer.
    named: bool,
    knows: Arc<Mutex<Option<f64>>>,
}
impl Net for Thinks {
    fn name(&self) -> &str {
        "stand-in"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        let body = match (r.url.contains("/generation?id=gen-1"), *self.knows.lock().unwrap()) {
            (true, Some(n)) => json!({"data": {"total_cost": n}}),
            (true, None) => json!({"error": "not yet"}),
            _ => json!({"id": "gen-2", "choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 1, "completion_tokens": 1, "cost": 0}}),
        };
        Ok(NetResponse { status: 200, url: r.url.clone(), headers: vec![], body: body.to_string().into_bytes(), truncated: false })
    }
    fn fetch_stream(&self, r: &NetRequest, on: &mut dyn FnMut(&[u8]) -> bool) -> Result<NetResponse> {
        let mut go_on = self.says.is_empty() || on(format!("data: {}\n\n", json!({"id": "gen-1", "choices": [{"delta": {"content": self.says}}]})).as_bytes());
        while go_on {
            std::thread::sleep(std::time::Duration::from_millis(50));
            go_on = on(b"");
        }
        let headers = if self.named { vec![("x-generation-id".into(), "gen-1".into())] } else { vec![] };
        Ok(NetResponse { status: 200, url: r.url.clone(), headers, body: vec![], truncated: false })
    }
}
impl Plugin for Thinks {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/service", "version": "1", "fills": "net"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Net(Arc::new(self.clone()))))
    }
}
/// Its reader has had enough the second time it is asked.
struct Reader(AtomicUsize);
impl Plugin for Reader {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/reader", "version": "1", "namespaces": ["reader"], "requires": {"extension_points": ["aiaccounts.follower@^1"]},
            "provides": [{"extension_point": "aiaccounts.follower", "operations": ["reader.hear"], "data": {"types": ["reader.page"], "op": "reader.hear"}}],
            "permissions": {"reader.hear": {"description": "Tell what is written", "default": ["plugin:@nuah/ai-accounts"]}},
            "operations": {"reader.hear": {"kind": "command", "permission": "reader.hear", "input": {"type": "object"}, "output": {"type": "object"}}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let n = Arc::new(AtomicUsize::new(self.0.load(Ordering::SeqCst)));
        b.provide("aiaccounts.follower", |_, _| Ok(json!({})));
        b.op("reader.hear", move |_, _| Ok(json!({"go_on": n.fetch_add(1, Ordering::SeqCst) == 0})));
    }
}

/// Stopped while the service thought: nobody knows what that cost, so what was kept aside counts, as an estimate, until the service says.
#[test]
fn a_question_stopped_during_silence_counts_what_was_kept_aside_until_the_service_tells() {
    for (says, named, known_later) in [("", false, false), ("", true, true), ("Half", false, true)] {
        let knows = Arc::new(Mutex::new(None));
        let mut p = asks(true, 200, json!({}), json!({}));
        p.plugins[0] = Arc::new(Thinks { says, named, knows: knows.clone() });
        p.plugins.push(Arc::new(nuah_ai_accounts::VendorOpenRouter));
        p.plugins.push(Arc::new(Reader(AtomicUsize::new(0))));
        p.prepare = Box::new(|_| ());
        let c = beside_the_limits(&p);
        let me = Identity::new("@nuah/ai-accounts", "p", &["plugin:@nuah/ai-accounts"]);
        let models = json!([{"model": "small", "context": 1_000_000, "price": {"input": 0.0, "output": 2.0, "currency": "USD"}}]);
        c.call_as(&me, "aiaccounts.shared.import", json!({"id": "s-one", "vendor": "openrouter", "key": "made-up-key-0001", "models": models}), None).unwrap();
        call(&c, "root", "budgets.set", json!({"source": "aiaccounts", "period": "month", "amount": 3, "currency": "USD", "stop": true})).unwrap();
        let q = |max: u64, item: bool| {
            let mut q = json!({"model": "s-one:small", "messages": [{"role": "user", "content": "Hi"}], "max": max});
            if item {
                q["item"] = json!({"type": "reader.page", "id": "one"});
            }
            call(&c, "ada", "aiaccounts.ask", q)
        };
        let spent = || {
            let l = call(&c, "root", "budgets.list", json!({})).unwrap()["budgets"][0].clone();
            assert_eq!(l["held"], 0.0, "{l}");
            l["spent"].as_f64().unwrap()
        };
        // a million tokens of answer are two dollars
        let a = q(1_000_000, true).unwrap();
        assert_eq!((&a["cut_by"], a.get("cost")), (&json!("stop"), None), "{a}");
        assert!((spent() - 2.0).abs() < 0.01, "{}", spent());
        let time = json!({"from": 0, "to": 9_000_000_000_000i64});
        let first = call(&c, "ada", "usage.list", time).unwrap()["records"][0].clone();
        assert_eq!((&first["estimated"], &first["id"]), (&json!(true), &a["used"]));
        over(&q(1_000_000, false).unwrap_err());
        // The next question on the account asks again, also one the estimate alone would stop: otherwise nothing would ever put it right.
        *knows.lock().unwrap() = Some(0.25);
        assert_eq!(q(1_000_000, false).is_ok(), known_later);
        assert!((spent() - if known_later { 0.25 } else { 2.0 }).abs() < 0.01, "{says:?} {named}: {}", spent());
    }
}
