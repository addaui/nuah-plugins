// SPDX-License-Identifier: Apache-2.0
//! Every state the limits can be in, beside a plugin that spends. The real `@nuah/usage` and `@nuah/budgets` stand beside it. Each crate that
//! spends includes this file, so all of them are held to the same behaviour.
#![allow(dead_code)]
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_usage::{Budgets, Usage};
use serde_json::{json, Value};
use std::sync::Arc;

/// A product that can spend: its plugins, how it is prepared, one paid piece of work by a member, and how often the service was asked.
pub struct Product {
    pub plugins: Vec<Arc<dyn Plugin>>,
    pub settings: Vec<(&'static str, Value)>,
    pub prepare: Box<dyn Fn(&Core)>,
    pub spend: Box<dyn Fn(&Core) -> Result<Value> + Sync>,
    pub asked: Box<dyn Fn() -> usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Is {
    NotInstalled,
    SwitchedOff,
    Fine,
    WrongVersion,
    WithoutTheOperation,
    NotGranted,
    Failing,
    Unclear,
}

/// The real plugin in another release; without the operation it is another plugin under the same id.
struct Other(Is);
impl Plugin for Other {
    fn manifest(&self) -> Manifest {
        let mut m = Budgets.manifest();
        match self.0 {
            Is::WrongVersion => m.version = "2.0.0".into(),
            Is::WithoutTheOperation => {
                return serde_json::from_value(json!({"id": m.id, "version": m.version, "namespaces": ["budgets"], "operations": {"budgets.ask": {"kind": "query"}}})).unwrap()
            }
            _ => {
                for op in ["budgets.check", "budgets.reserve"] {
                    m.operations.get_mut(op).unwrap().output = json!({"type": "object"});
                }
            }
        }
        m
    }
    fn bind(&self, b: &mut Bindings) {
        match self.0 {
            Is::WithoutTheOperation => b.op("budgets.ask", |_, _| Ok(json!({"allowed": true}))),
            Is::WrongVersion => Budgets.bind(b),
            is => {
                Budgets.bind(b);
                for op in ["budgets.check", "budgets.reserve"] {
                    b.op(op, move |_, _| if is == Is::Failing { Err(Error::internal("cannot count")) } else { Ok(json!({"maybe": 1})) });
                }
            }
        }
    }
}

fn start(is: Is, p: &Product) -> Core {
    let mut plugins: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(Usage)];
    plugins.extend(p.plugins.iter().cloned());
    // what the operator granted while everything was well
    let mut manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    manifests.push(Budgets.manifest());
    let mut profile = Profile { name: "t".into(), enabled: manifests.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    for m in &manifests {
        // without the guard of the limits, so it is the plugin's own question that is tried
        let grants: Vec<String> = asks(m, manifests.iter()).into_iter().map(|a| a.grant).filter(|g| !g.starts_with("hook:")).collect();
        profile.grants.insert(m.id.clone(), grants);
    }
    for (id, s) in &p.settings {
        profile.settings.insert(id.to_string(), s.clone());
    }
    match is {
        Is::NotInstalled | Is::SwitchedOff => profile.enabled.retain(|id| id != "@nuah/budgets"),
        Is::NotGranted => profile.grants.values_mut().for_each(|g| g.retain(|g| !g.starts_with("call:@nuah/budgets:"))),
        Is::WithoutTheOperation => {
            profile.grants.remove("@nuah/budgets");
        }
        _ => {}
    }
    match is {
        Is::NotInstalled => {}
        Is::WrongVersion | Is::WithoutTheOperation | Is::Failing | Is::Unclear => plugins.push(Arc::new(Other(is))),
        _ => plugins.push(Arc::new(Budgets)),
    }
    let core = Core::start(&Distribution { name: "t".into(), catalog: Catalog(plugins), profile }).unwrap_or_else(|p| panic!("{is:?}: {:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>()));
    (p.prepare)(&core);
    core
}

pub fn call(c: &Core, who: &str, op: &str, i: Value) -> Result<Value> {
    let role = if who == "root" { "admin" } else { "member" };
    c.call_as(&Identity::new(who, who, &[role]), op, i, None).map(|r| r.output)
}
fn ok(c: &Core, who: &str, op: &str, i: Value) -> Value {
    call(c, who, op, i).unwrap_or_else(|e| panic!("{op}: {e:?}"))
}

/// Within the limit it works; past it nothing reaches the service. `refused` reads the plugin's own refusal.
pub fn a_real_limit_holds(source: &str, make: impl Fn() -> Product, refused: impl Fn(&Error)) {
    let p = make();
    let c = start(Is::Fine, &p);
    assert!(c.warnings().is_empty(), "{:?}", c.warnings());
    ok(&c, "root", "budgets.set", json!({"source": source, "period": "month", "amount": 5, "currency": "USD", "stop": true}));
    // for those who do not know what they cost
    ok(&c, "root", "budgets.price.set", json!({"source": source, "cost": {"amount": 1, "currency": "USD"}}));
    let before = (p.asked)();
    (p.spend)(&c).unwrap_or_else(|e| panic!("within the limit: {e:?}"));
    assert_eq!((p.asked)(), before + 1);
    ok(&c, "ada", "usage.record", json!({"source": source, "what": "test", "units": {}, "cost": {"amount": 5, "currency": "USD"}}));
    refused(&(p.spend)(&c).expect_err("the limit is used up"));
    assert_eq!((p.asked)(), before + 1, "nothing left for the service");
}

/// Limits nobody wants do not stop anything; limits that are wanted and cannot answer stop everything that costs.
pub fn only_wanted_limits_stop_the_work(source: &str, make: impl Fn() -> Product) {
    for is in [Is::NotInstalled, Is::SwitchedOff] {
        let p = make();
        let c = start(is, &p);
        let before = (p.asked)();
        (p.spend)(&c).unwrap_or_else(|e| panic!("{is:?}: {e:?}"));
        assert_eq!((p.asked)(), before + 1, "{is:?}");
        assert!(c.warnings().is_empty(), "{is:?}: {:?}", c.warnings());
    }
    for (is, told) in [
        (Is::WrongVersion, Some("wrong_version")),
        (Is::WithoutTheOperation, Some("not_offered")),
        (Is::NotGranted, Some("not_granted")),
        (Is::Failing, None),
        (Is::Unclear, None),
    ] {
        let p = make();
        let c = start(is, &p);
        let before = (p.asked)();
        let e = (p.spend)(&c).expect_err(&format!("{is:?} must stop it"));
        assert_eq!((p.asked)(), before, "{is:?}: nothing was sent");
        assert_eq!(e.reason, Some(format!("{source}.budget_unknown")), "{is:?}");
        assert_eq!((e.category, e.message.as_str()), (Category::Unsupported, "The spending limits could not be checked, so nothing was sent. An administrator repairs the budgets plugin, or switches it off to go on without limits."), "{is:?}");
        let records = ok(&c, "root", "usage.list", json!({"from": 0, "to": 9_000_000_000_000i64}))["records"].clone();
        assert_eq!(records, json!([]), "{is:?}: nothing is counted");
        // the operator is told at the start, where the platform can know it
        let why: Vec<&str> = c.warnings().iter().filter(|w| w.plugins[1] == "@nuah/budgets").filter_map(|w| w.details["why"].as_str()).collect();
        match told {
            Some(t) => assert!(!why.is_empty() && why.iter().all(|w| *w == t), "{is:?}: {why:?}"),
            None => assert!(why.is_empty(), "{is:?}: {why:?}"),
        }
    }
}

/// The product beside the real plugins, with no limit yet.
pub fn beside_the_limits(p: &Product) -> Core {
    start(Is::Fine, p)
}

/// A limit that has money for one and a half. `one` is what one piece of work can cost; it is also the price an administrator gave, for those
/// who do not know it themselves.
fn for_one(source: &str, one: f64, p: &Product) -> (Core, Box<dyn Fn(&Core) -> f64>) {
    let c = start(Is::Fine, p);
    ok(&c, "root", "budgets.price.set", json!({"source": source, "cost": {"amount": one, "currency": "USD"}}));
    ok(&c, "root", "budgets.set", json!({"source": source, "period": "month", "amount": one * 1.5, "currency": "USD", "stop": true}));
    let gone = |c: &Core| {
        let l = &ok(c, "root", "budgets.list", json!({}))["budgets"][0];
        assert_eq!(l["held"], 0.0, "nothing is left open");
        l["spent"].as_f64().unwrap()
    };
    (c, Box::new(gone))
}

/// Two at the same moment, and money for one: one goes, and the other sends nothing.
pub fn two_at_once_with_money_for_one(source: &str, one: f64, make: impl Fn() -> Product, refused: impl Fn(&Error)) {
    for _ in 0..5 {
        let p = make();
        let (c, _) = for_one(source, one, &p);
        let before = (p.asked)();
        let line = std::sync::Barrier::new(2);
        let ends: Vec<Result<Value>> = std::thread::scope(|s| {
            let (c, line, spend) = (&c, &line, &p.spend);
            let all: Vec<_> = (0..2)
                .map(|_| {
                    s.spawn(move || {
                        line.wait();
                        spend(c)
                    })
                })
                .collect();
            all.into_iter().map(|t| t.join().unwrap()).collect()
        });
        let no: Vec<&Error> = ends.iter().filter_map(|e| e.as_ref().err()).collect();
        assert_eq!((no.len(), (p.asked)()), (1, before + 1), "{ends:?}");
        refused(no[0]);
    }
}

/// Nobody knows how it ended, as after a timeout: all of it counts, and the next one finds too little left.
pub fn an_unknown_end_counts_in_full(source: &str, one: f64, make: impl Fn() -> Product) {
    let p = make();
    let (c, gone) = for_one(source, one, &p);
    let before = (p.asked)();
    (p.spend)(&c).expect_err("the service gave no answer");
    assert!((gone(&c) - one).abs() < 1e-6, "{} of {one}", gone(&c));
    (p.spend)(&c).expect_err("too little is left");
    assert_eq!((p.asked)(), before + 1);
}

/// The service clearly refused before it did anything: the money is there again.
pub fn a_clear_refusal_costs_nothing(source: &str, one: f64, make: impl Fn() -> Product) {
    let p = make();
    let (c, gone) = for_one(source, one, &p);
    let before = (p.asked)();
    for _ in 0..2 {
        (p.spend)(&c).expect_err("the service refuses");
    }
    assert_eq!((gone(&c), (p.asked)()), (0.0, before + 2));
}

/// More than is left, though something is left.
pub fn a_call_that_is_too_dear_sends_nothing(source: &str, one: f64, make: impl Fn() -> Product) {
    let p = make();
    let (c, gone) = for_one(source, one, &p);
    let before = (p.asked)();
    (p.spend)(&c).expect_err("it costs too much");
    assert_eq!((gone(&c), (p.asked)()), (0.0, before));
}
