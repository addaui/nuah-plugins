// SPDX-License-Identifier: Apache-2.0
//! The two kinds that cost money for each message, in every state the limits can be in. Against a stand-in network.
#[path = "../../nuah-spending/tests/states/mod.rs"]
mod states;
use nuah_adapters::SecretsFile;
use nuah_channels::{kind_plugins, Channels};
use nuah_kernel::*;
use nuah_spending::UNKNOWN;
use serde_json::{json, Value};
use states::*;
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Answers every request with one status, or with nothing at all for 0.
#[derive(Clone)]
struct Web(Arc<AtomicUsize>, Arc<AtomicU16>);
impl Net for Web {
    fn name(&self) -> &str {
        "@test/web"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        self.0.fetch_add(1, Ordering::SeqCst);
        match self.1.load(Ordering::SeqCst) {
            0 => Err(Error::internal("no answer")),
            status => Ok(NetResponse { status, url: r.url.clone(), headers: vec![], body: b"{}".to_vec(), truncated: false }),
        }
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

const PAID: [&str; 2] = ["sms", "whatsapp"];
fn fields(ns: &str) -> Value {
    match ns {
        "sms" => json!({"sid": "AC1", "token": "made-up-token-1", "from": "+15550001", "to": "+15550002"}),
        "whatsapp" => json!({"token": "made-up-token-1", "phone_number_id": "1", "to": "15550002"}),
        "slack" => json!({"url": "https://hooks.slack.com/x"}),
        _ => json!({"url": "https://discord.com/api/webhooks/x"}),
    }
}
fn product(ns: &'static str, status: u16, price: Option<f64>, words: &'static str) -> Product {
    static N: AtomicUsize = AtomicUsize::new(0);
    let file = std::env::temp_dir().join(format!("channels-limits-{}-{}.key", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let web = Web(Default::default(), Arc::new(AtomicU16::new(status)));
    let mut plugins: Vec<Arc<dyn Plugin>> = vec![Arc::new(web.clone()), Arc::new(SecretsFile), Arc::new(Channels)];
    plugins.extend(kind_plugins());
    let mut settings = vec![("@nuah/secrets-file", json!({"key_file": file}))];
    if let Some(p) = price {
        settings.push((if ns == "sms" { "@nuah/channel-sms" } else { "@nuah/channel-whatsapp" }, json!({"price": {"amount": p, "currency": "USD"}})));
    }
    let id = Arc::new(Mutex::new(String::new()));
    let kept = id.clone();
    Product {
        plugins,
        settings,
        prepare: Box::new(move |c| {
            let a = call(c, "ada", &format!("{ns}.add"), json!({"label": "Mine", "fields": fields(ns)})).unwrap();
            *kept.lock().unwrap() = a["id"].as_str().unwrap().into();
        }),
        spend: Box::new(move |c| {
            let to = id.lock().unwrap().clone();
            call(c, "ada", &format!("{ns}.send"), json!({"id": to, "text": words}))
        }),
        asked: Box::new(move || web.0.load(Ordering::SeqCst)),
    }
}
fn records(c: &Core) -> Vec<Value> {
    call(c, "ada", "usage.list", json!({"from": 0, "to": 9_000_000_000_000i64})).unwrap()["records"].as_array().unwrap().clone()
}
fn over(ns: &'static str, why: &'static str) -> impl Fn(&Error) {
    move |e| assert!(e.reason == Some(format!("{ns}.over_budget")) && e.params["why"] == why && e.params["reason"].is_string(), "{e:?}")
}

#[test]
fn a_limit_holds_and_limits_that_cannot_answer_stop_a_message() {
    for ns in PAID {
        for price in [None, Some(1.0)] {
            a_real_limit_holds(ns, || product(ns, 200, price, "Hi"), over(ns, "used_up"));
        }
        only_wanted_limits_stop_the_work(ns, || product(ns, 200, Some(1.0), "Hi"));
    }
    assert!(UNKNOWN.contains("nothing was sent"));
}

#[test]
fn of_two_messages_at_once_with_money_for_one_one_is_sent() {
    for ns in PAID {
        two_at_once_with_money_for_one(ns, 1.0, || product(ns, 200, Some(1.0), "Hi"), over(ns, "not_enough"));
    }
}

#[test]
fn a_message_nobody_knows_the_end_of_counts_and_a_refused_one_does_not() {
    for ns in PAID {
        for status in [0, 302, 408, 500] {
            an_unknown_end_counts_in_full(ns, 1.0, || product(ns, status, Some(1.0), "Hi"));
        }
        for status in [400, 401, 429] {
            a_clear_refusal_costs_nothing(ns, 1.0, || product(ns, status, Some(1.0), "Hi"));
        }
    }
}

/// As everywhere: a cost nobody knows cannot be held to a limit that stops, and goes on where none does.
#[test]
fn without_a_price_only_a_limit_that_stops_refuses() {
    for ns in PAID {
        for price in [None, Some(0.0)] {
            let p = product(ns, 200, price, "Hi");
            let c = beside_the_limits(&p);
            (p.spend)(&c).unwrap();
            let r = &records(&c)[0];
            assert_eq!((&r["source"], &r["what"], &r["item"]["type"], &r["units"]["messages"], r.get("cost"), &r["shared"]), (&json!(ns), &json!("message"), &json!(format!("{ns}.connection")), &json!(1), None, &json!(false)));
            call(&c, "root", "budgets.set", json!({"period": "month", "amount": 5, "currency": "USD", "stop": true})).unwrap();
            over(ns, "no_price")(&(p.spend)(&c).unwrap_err());
            assert_eq!((p.asked)(), 1);
        }
    }
}

/// A long text message goes as several, and each is paid for. Other scripts fit fewer letters in one.
#[test]
fn a_long_text_message_counts_each_of_its_parts() {
    let long: &'static str = Box::leak("a".repeat(161).into_boxed_str());
    let whole: &'static str = Box::leak("a".repeat(160).into_boxed_str());
    let braces: &'static str = Box::leak("{".repeat(81).into_boxed_str());
    let arabic: &'static str = Box::leak("\u{645}".repeat(71).into_boxed_str());
    let faces: &'static str = Box::leak("\u{1F600}".repeat(36).into_boxed_str());
    let two: &'static str = Box::leak("\u{645}".repeat(134).into_boxed_str());
    // 33 faces fill a part of 67, because half a face does not fit
    let three: &'static str = Box::leak("\u{1F600}".repeat(67).into_boxed_str());
    for (words, parts) in [("Hi", 1), (two, 2), (three, 3), (whole, 1), (long, 2), (braces, 2), (arabic, 2), (faces, 2)] {
        let p = product("sms", 200, Some(0.5), words);
        let c = beside_the_limits(&p);
        (p.spend)(&c).unwrap();
        let r = &records(&c)[0];
        assert_eq!((&r["units"], &r["cost"]["amount"], &r["estimated"]), (&json!({"messages": 1, "parts": parts}), &json!(0.5 * parts as f64), &json!(true)));
        a_call_that_is_too_dear_sends_nothing("sms", 0.3, || product("sms", 200, Some(0.5), words));
    }
    let p = product("whatsapp", 200, Some(0.5), arabic);
    let c = beside_the_limits(&p);
    (p.spend)(&c).unwrap();
    assert_eq!((&records(&c)[0]["units"], &records(&c)[0]["cost"]["amount"]), (&json!({"messages": 1}), &json!(0.5)));
}

/// Limits that keep money aside and then cannot say what became of it.
struct Forgetful;
impl Plugin for Forgetful {
    fn manifest(&self) -> Manifest {
        nuah_usage::Budgets.manifest()
    }
    fn bind(&self, b: &mut Bindings) {
        nuah_usage::Budgets.bind(b);
        b.op("budgets.settle", |_, _| Err(Error::internal("the book is full")));
    }
}

/// It is on its way, so whoever sent it hears that, and does not send it again.
#[test]
fn a_message_that_was_sent_is_sent_also_when_nobody_can_write_it_down() {
    use nuah_adapters::*;
    for ns in PAID {
        let p = product(ns, 200, Some(1.0), "Hi");
        let mut plugins: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(nuah_usage::Usage), Arc::new(Forgetful)];
        plugins.extend(p.plugins.iter().cloned());
        let cards: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
        let mut profile = Profile { name: "t".into(), enabled: cards.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
        for m in &cards {
            profile.grants.insert(m.id.clone(), asks(m, cards.iter()).into_iter().map(|a| a.grant).filter(|g| !g.starts_with("hook:")).collect());
        }
        profile.settings.extend(p.settings.iter().map(|(id, s)| (id.to_string(), s.clone())));
        let c = Core::start(&Distribution { name: "t".into(), catalog: Catalog(plugins), profile }).unwrap_or_else(|p| panic!("{p:#?}"));
        (p.prepare)(&c);
        assert_eq!(((p.spend)(&c).unwrap(), (p.asked)(), records(&c).len()), (json!({"ok": true}), 1, 0));
    }
}

#[test]
fn what_costs_nothing_asks_no_limit() {
    for m in kind_plugins().iter().map(|k| k.manifest()) {
        assert_eq!(!m.imports.is_empty(), ["@nuah/channel-sms", "@nuah/channel-whatsapp"].contains(&m.id.as_str()), "{}", m.id);
    }
    let p = product("slack", 200, None, "Hi");
    let c = beside_the_limits(&p);
    call(&c, "root", "budgets.set", json!({"period": "month", "amount": 5, "currency": "USD", "stop": true})).unwrap();
    (p.spend)(&c).unwrap();
    assert!(records(&c).is_empty());
}
