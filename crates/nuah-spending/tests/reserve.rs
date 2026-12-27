// SPDX-License-Identifier: Apache-2.0
//! Money kept aside before paid work, by the smallest plugin that spends: a shop that knows nothing of what it sells.
mod states;
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_spending::{Most, Spend, Stopped, Used};
use nuah_usage::{Budgets, Usage};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};

const DAY: i64 = 86_400_000;
/// 10 December 2026, noon in UTC.
const NOW: i64 = 20_797 * DAY + DAY / 2;

/// `most` and `cost` come from the test, `end` is how the work ends. `sold` counts what reached the service.
#[derive(Clone, Default)]
struct Shop {
    sold: Arc<AtomicUsize>,
    /// Everybody waits here after the money is kept aside, or was refused, and before anybody says how it ended.
    gate: Option<Arc<Barrier>>,
}
impl Plugin for Shop {
    fn manifest(&self) -> Manifest {
        let mut imports = nuah_spending::imports();
        imports["usage"]["operations"] = json!(["usage.record", "usage.correct"]);
        serde_json::from_value(json!({"id": "@test/shop", "version": "1.0.0", "namespaces": ["shop"], "imports": imports,
            "operations": {"shop.buy": {"kind": "outbound", "signed_in": true, "input": {"type": "object"}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let me = self.clone();
        b.outbound("shop.buy", move |cx, i| {
            let most = match (&i["most"], i["free"] == true) {
                (_, true) => Most::Free { currency: "USD" },
                (Value::Null, _) => Most::Unknown,
                (n, _) => Most::UpTo { amount: n.as_f64().unwrap(), currency: "USD" },
            };
            let spend = Spend { source: "shop", what: i["what"].as_str().unwrap_or("apple"), times: i["times"].as_u64().unwrap_or(1) as u32, item: i["at"].as_str().map(|id| ("shop.till", id)), most };
            let kept = nuah_spending::reserve(cx, spend);
            if let Some(g) = &me.gate {
                g.wait();
            }
            let mut kept = match kept {
                Ok(k) => k,
                Err(Stopped::Refused { reason, why }) => return Err(Error::reason(Category::Denied, "shop.over", "no").with_params(json!({"reason": reason, "why": why}))),
                Err(Stopped::Unknown) => return Err(nuah_spending::unknown("shop")),
            };
            if i["hand"] == true {
                let held = kept.hold(cx).map(|id| id.map(String::from)).map_err(|s| Error::internal(&format!("{s:?}")))?;
                let again = kept.hold(cx).map(|id| id.map(String::from)).ok().flatten();
                let end = kept.spent(cx, Used { units: json!({}), cost: None, ok: true, shared: false });
                return Ok(json!({"held": held, "same": held == again, "written": end.is_some()}));
            }
            me.sold.fetch_add(1, Ordering::SeqCst);
            let cost = i["cost"].as_f64().map(|n| json!({"amount": n, "currency": "USD"}));
            Ok(match i["end"].as_str() {
                Some("crash") => {
                    drop(kept);
                    json!({})
                }
                Some("not sent") => {
                    kept.nothing_spent(cx);
                    json!({})
                }
                Some("lost") => {
                    let entry = kept.spent(cx, Used { units: json!({}), cost: None, ok: false, shared: true });
                    // the service tells later what it was
                    if let Some(n) = i["later"].as_f64() {
                        cx.call_as_self("usage.correct", json!({"id": entry, "cost": {"amount": n, "currency": "USD"}}))?;
                    }
                    json!({"written": entry.is_some()})
                }
                _ => json!({"written": kept.spent(cx, Used { units: json!({"pieces": 1, "weight": null}), cost, ok: true, shared: true }).is_some()}),
            })
        });
    }
}

struct World {
    core: Core,
    clock: Arc<FixedClock>,
    sold: Arc<AtomicUsize>,
}
fn who(n: &str) -> Identity {
    Identity::new(n, n, if n == "root" { &["admin", "member"] } else { &["member"] })
}
struct Dir(std::path::PathBuf);
impl Dir {
    fn new() -> Dir {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!("nuah-spending-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn start(dir: &Dir, at: i64, gate: Option<usize>, more: Vec<Arc<dyn Plugin>>, change: impl Fn(&mut Profile)) -> World {
    let clock = FixedClock::at(at);
    let shop = Shop { gate: gate.map(|n| Arc::new(Barrier::new(n))), ..Default::default() };
    let sold = shop.sold.clone();
    let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterSqlite), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(shop)];
    all.extend(more);
    let cards: Vec<Manifest> = all.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "t".into(), enabled: cards.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    p.enabled.sort();
    for m in &cards {
        p.grants.insert(m.id.clone(), asks(m, cards.iter()).into_iter().map(|a| a.grant).collect());
    }
    p.settings.insert("@nuah/db-sqlite".into(), json!({"path": dir.0.join("data.db")}));
    change(&mut p);
    let core = Core::start(&Distribution { name: "t".into(), catalog: Catalog(all), profile: p }).unwrap_or_else(|e| panic!("{e:#?}"));
    World { core, clock, sold }
}
fn both() -> Vec<Arc<dyn Plugin>> {
    vec![Arc::new(Usage), Arc::new(Budgets)]
}
impl World {
    fn call(&self, n: &str, op: &str, i: Value) -> Result<Value> {
        self.core.call_as(&who(n), op, i, None).map(|r| r.output)
    }
    fn ok(&self, n: &str, op: &str, i: Value) -> Value {
        self.call(n, op, i).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    fn buy(&self, n: &str, i: Value) -> Value {
        self.ok(n, "shop.buy", i)
    }
    /// Why it was refused; nothing reached the shop.
    fn no(&self, n: &str, i: Value) -> String {
        let before = self.sold.load(Ordering::SeqCst);
        let e = self.call(n, "shop.buy", i).expect_err("it should be refused");
        assert_eq!((e.reason.as_deref(), self.sold.load(Ordering::SeqCst)), (Some("shop.over"), before));
        assert!(e.params["reason"].as_str().is_some_and(|r| !r.is_empty()));
        e.params["why"].as_str().unwrap().into()
    }
    fn limit(&self, more: Value) -> Value {
        let mut i = json!({"source": "shop", "period": "month", "amount": 10, "currency": "USD", "stop": true});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.ok("root", "budgets.set", i)
    }
    /// (spent, held) of the only limit.
    fn state(&self) -> (f64, f64) {
        let b = self.ok("root", "budgets.list", json!({}))["budgets"][0].clone();
        (b["spent"].as_f64().unwrap(), b["held"].as_f64().unwrap())
    }
    fn records(&self, n: &str) -> Vec<Value> {
        self.ok(n, "usage.list", json!({"from": 0, "to": NOW + 400 * DAY}))["records"].as_array().unwrap().clone()
    }
}

fn product() -> states::Product {
    let shop = Shop::default();
    let sold = shop.sold.clone();
    states::Product {
        plugins: vec![Arc::new(shop)],
        settings: vec![],
        prepare: Box::new(|_| ()),
        spend: Box::new(|c| states::call(c, "ada", "shop.buy", json!({"most": 1, "cost": 0.5}))),
        asked: Box::new(move || sold.load(Ordering::SeqCst)),
    }
}
#[test]
fn a_real_limit_holds_for_who_reserves() {
    states::a_real_limit_holds("shop", product, |e| assert!(e.reason.as_deref() == Some("shop.over") && e.params["why"] == "used_up", "{e:?}"));
}
#[test]
fn limits_that_cannot_answer_stop_who_reserves_and_limits_nobody_wants_do_not() {
    states::only_wanted_limits_stop_the_work("shop", product);
}

/// Thirty at once with money for ten. All ask before anybody has said what it cost.
#[test]
fn many_at_once_never_pass_a_limit() {
    for limit in [json!({}), json!({"item": {"type": "shop.till", "id": "t1"}}), json!({"what": "apple"})] {
        let dir = Dir::new();
        let w = start(&dir, NOW, Some(30), both(), |_| {});
        w.limit(limit.clone());
        let runs: Vec<_> = (0..30)
            .map(|n| {
                let core = w.core.clone();
                std::thread::spawn(move || core.call_as(&who(["ada", "sam", "eve"][n % 3]), "shop.buy", json!({"most": 1, "cost": 1, "at": "t1"}), None).is_ok())
            })
            .collect();
        let through = runs.into_iter().map(|r| r.join().unwrap()).filter(|x| *x).count();
        assert_eq!((through, w.sold.load(Ordering::SeqCst), w.state()), (10, 10, (10.0, 0.0)), "{limit}");
    }
}

/// Without a gate they ask, pay and settle in any order. A use is never counted twice on the way, so all ten places are used.
#[test]
fn settling_beside_others_never_loses_or_doubles_a_place() {
    let dir = Dir::new();
    let w = start(&dir, NOW, None, both(), |_| {});
    w.limit(json!({}));
    let runs: Vec<_> = (0..8)
        .map(|_| {
            let core = w.core.clone();
            std::thread::spawn(move || (0..5).filter(|_| core.call_as(&who("ada"), "shop.buy", json!({"most": 1, "cost": 1}), None).is_ok()).count())
        })
        .collect();
    assert_eq!(runs.into_iter().map(|r| r.join().unwrap()).sum::<usize>(), 10);
    assert_eq!(w.state(), (10.0, 0.0));
}

#[test]
fn a_crash_after_keeping_aside_goes_on_counting_until_somebody_gives_it_back() {
    let dir = Dir::new();
    let w = start(&dir, NOW, None, both(), |_| {});
    w.limit(json!({}));
    w.buy("ada", json!({"most": 8, "end": "crash"}));
    assert_eq!(w.state(), (0.0, 8.0));
    drop(w);
    let w = start(&dir, NOW + 60_000, None, both(), |_| {});
    assert_eq!((w.state(), w.no("sam", json!({"most": 3}))), ((0.0, 8.0), "not_enough".into()));
    // its time is over: the call had most likely been paid, so it goes on counting, and stops nothing that still fits
    w.clock.advance(16 * 60_000);
    assert_eq!((w.state(), w.no("sam", json!({"most": 3}))), ((0.0, 8.0), "not_enough".into()));
    w.buy("sam", json!({"most": 2, "cost": 1}));
    // a limit for a day has it on its own day only
    let day = w.limit(json!({"period": "day", "amount": 9}))["id"].clone();
    assert_eq!(w.no("sam", json!({"most": 1})), "used_up");
    w.clock.advance(DAY);
    w.buy("sam", json!({"most": 1, "cost": 0.5}));
    w.ok("root", "budgets.remove", json!({"id": day}));
    assert_eq!(w.state(), (1.5, 8.0), "the month still has it");
    // an administrator sees it, not whose it was, and lets go of it when nothing was spent
    let open = w.ok("root", "budgets.unwritten", json!({}))["unwritten"].clone();
    assert_eq!((&open[0]["stops"], &open[0]["cost"]["amount"], &open[0]["at"], open.to_string().contains("ada")), (&json!(false), &json!(8.0), &json!(NOW), false));
    let id = open[0]["id"].clone();
    assert_eq!(w.call("sam", "budgets.release", json!({"id": id, "nothing_spent": true})).unwrap_err().category, Category::Denied);
    assert_eq!(w.call("root", "budgets.release", json!({"id": id})).unwrap_err().category, Category::Invalid, "it stops nothing, so there is only one thing to say");
    w.ok("root", "budgets.release", json!({"id": id, "nothing_spent": true}));
    assert_eq!(w.state(), (1.5, 0.0));
    // work that is still going on is nobody's to let go of, and a new month begins with nothing
    let kept = w.buy("ada", json!({"most": 4, "end": "crash"}));
    assert!(kept.is_object() && w.ok("root", "budgets.unwritten", json!({}))["unwritten"] == json!([]));
    w.clock.advance(31 * DAY);
    assert_eq!(w.state(), (0.0, 0.0));
}

#[test]
fn what_it_really_cost_counts_and_the_rest_is_given_back() {
    let dir = Dir::new();
    let w = start(&dir, NOW, None, both(), |_| {});
    w.limit(json!({}));
    assert_eq!(w.buy("ada", json!({"most": 6, "cost": 1.5, "at": "t1"}))["written"], true);
    assert_eq!(w.state(), (1.5, 0.0));
    let r = &w.records("ada")[0];
    assert_eq!((&r["person"], &r["by"], &r["item"]["id"], &r["units"], &r["estimated"]), (&json!("ada"), &json!("@test/shop"), &json!("t1"), &json!({"pieces": 1}), &Value::Null));
    // nothing was sent: nothing is written, and all of it is given back
    w.buy("ada", json!({"most": 6, "end": "not sent"}));
    assert_eq!((w.state(), w.records("ada").len()), ((1.5, 0.0), 1));
    // the service did not say, or nobody knows how it ended: what was kept aside counts, and shows that it is no more than that
    w.buy("ada", json!({"most": 2, "end": "lost"}));
    let r = w.records("ada").into_iter().find(|r| r["ok"] == false).unwrap();
    assert_eq!((w.state(), &r["cost"]["amount"], &r["estimated"]), ((3.5, 0.0), &json!(2.0), &json!(true)));
    // more than was kept aside is counted as it is, and the next one is stopped
    w.buy("ada", json!({"most": 1, "cost": 20}));
    assert_eq!((w.state().0, w.no("ada", json!({"most": 1}))), (23.5, "used_up".into()));
}

/// An answer that broke off keeps its whole reservation, for longer than reservations last, until the service says what it was.
#[test]
fn a_call_with_an_unknown_end_counts_in_full_until_its_cost_is_known() {
    for limits in [true, false] {
        let dir = Dir::new();
        let w = start(&dir, NOW, None, if limits { both() } else { vec![Arc::new(Usage)] }, |_| {});
        if limits {
            w.limit(json!({}));
        }
        w.buy("ada", json!({"most": 8, "end": "lost"}));
        w.clock.advance(DAY);
        if limits {
            assert_eq!((w.state(), w.no("ada", json!({"most": 3}))), ((8.0, 0.0), "not_enough".into()));
        }
        w.buy("sam", json!({"most": 2, "end": "lost", "later": 0.5}));
        let sum = w.ok("sam", "usage.summary", json!({"from": 0, "to": NOW + DAY * 9, "by": "source"}))["totals"][0]["cost"].clone();
        assert_eq!(sum, 0.5);
        if limits {
            assert_eq!(w.state(), (8.5, 0.0));
        }
    }
}

/// Another plugin makes the call, and wants to see what was kept aside for it. What is free has to have something to show too.
#[test]
fn what_was_kept_aside_can_be_named_to_who_makes_the_call() {
    let dir = Dir::new();
    let w = start(&dir, NOW, None, both(), |_| {});
    w.limit(json!({}));
    for (i, spent) in [(json!({"most": 2, "hand": true}), 2.0), (json!({"free": true, "hand": true}), 2.0)] {
        let a = w.buy("ada", i);
        assert!(a["held"].is_string() && a["same"] == true && a["written"] == true, "{a}");
        assert_eq!(w.state(), (spent, 0.0));
    }
    let dir = Dir::new();
    let w = start(&dir, NOW, None, vec![Arc::new(Usage)], |_| {});
    assert_eq!(w.buy("ada", json!({"most": 2, "hand": true})), json!({"held": null, "same": true, "written": true}));
}

#[test]
fn work_of_unknown_cost_stops_under_a_limit_until_an_administrator_gives_a_price() {
    let dir = Dir::new();
    let w = start(&dir, NOW, None, both(), |_| {});
    // no limit that stops: it goes on, and the book says that the price is not known
    w.limit(json!({"stop": false}));
    w.buy("ada", json!({}));
    assert_eq!((w.records("ada")[0].get("cost"), w.state()), (None, (0.0, 0.0)));
    w.limit(json!({}));
    assert_eq!(w.no("ada", json!({})), "no_price");
    assert_eq!(w.no("ada", json!({"most": 0})), "no_price", "a missing price that arrives as zero is not free");
    w.buy("ada", json!({"free": true}));

    let price = |i: Value| w.call("root", "budgets.price.set", i);
    let usd = |n: f64| json!({"amount": n, "currency": "USD"});
    assert_eq!(price(json!({"source": "shop", "cost": usd(0.0)})).unwrap_err().category, Category::Invalid, "zero alone is not free");
    assert_eq!(price(json!({"source": "shop", "cost": usd(1.0), "free": true})).unwrap_err().category, Category::Invalid);
    assert_eq!(w.call("ada", "budgets.price.set", json!({"source": "shop", "cost": usd(0.0), "free": true})).unwrap_err().category, Category::Denied);
    let all = price(json!({"source": "shop", "cost": usd(4.0)})).unwrap()["id"].clone();
    price(json!({"source": "shop", "what": "leaf", "cost": usd(0.0), "free": true})).unwrap();
    w.buy("ada", json!({}));
    w.buy("ada", json!({"what": "leaf"}));
    assert_eq!(w.state(), (4.0, 0.0), "the given price fills the limit; what is free does not");
    w.buy("ada", json!({}));
    assert_eq!(w.no("ada", json!({})), "not_enough");
    w.ok("root", "budgets.price.remove", json!({"id": all}));
    assert_eq!(w.no("ada", json!({})), "no_price");
    assert_eq!(w.ok("root", "budgets.price.list", json!({}))["prices"].as_array().unwrap().len(), 1);
}

#[test]
fn a_limit_on_one_item_or_one_kind_leaves_the_others_alone() {
    let dir = Dir::new();
    let w = start(&dir, NOW, None, both(), |_| {});
    let buy = |at: &str, what: &str| w.call("ada", "shop.buy", json!({"most": 5, "cost": 5, "at": at, "what": what})).map_err(|e| e.params["why"].clone());
    w.limit(json!({"item": {"type": "shop.till", "id": "t1"}, "amount": 5}));
    buy("t2", "apple").unwrap();
    buy("t1", "apple").unwrap();
    assert_eq!(buy("t1", "pear").unwrap_err(), "used_up", "every kind of use of the item counts");
    buy("t2", "pear").unwrap();
    // set in the middle of the month, it counts what was there before
    w.limit(json!({"what": "pear", "amount": 6}));
    assert_eq!(buy("t2", "pear").unwrap_err(), "not_enough");
    buy("t2", "apple").unwrap();
    w.limit(json!({"what": "apple", "item": {"type": "shop.till", "id": "t2"}, "amount": 11}));
    assert_eq!(buy("t2", "apple").unwrap_err(), "not_enough");
    buy("t3", "apple").unwrap();
    assert_eq!(w.ok("root", "budgets.list", json!({}))["budgets"].as_array().unwrap().len(), 3);
    // who only asks does not say which part it is: a doubt stops it
    assert_eq!(w.ok("ada", "budgets.check", json!({"source": "shop"}))["allowed"], false);
    assert_eq!(w.ok("ada", "budgets.check", json!({"source": "barn"}))["allowed"], true);
}

#[test]
fn a_name_the_book_would_refuse_is_refused_before_anything_is_spent() {
    let dir = Dir::new();
    let w = start(&dir, NOW, None, both(), |_| {});
    let e = w.call("ada", "shop.buy", json!({"most": 2, "cost": 1, "what": "two\nlines"})).unwrap_err();
    assert_eq!((e.reason.as_deref(), w.sold.load(Ordering::SeqCst)), (Some("shop.budget_unknown"), 0));
}

/// A book that takes nothing for a while.
#[test]
fn a_full_book_stops_everybody_the_limit_covers_and_heals() {
    let dir = Dir::new();
    let full = Arc::new(AtomicBool::new(false));
    let w = start(&dir, NOW, None, vec![Arc::new(Full(full.clone())), Arc::new(Budgets)], |_| {});
    w.limit(json!({}));
    full.store(true, Ordering::SeqCst);
    assert_eq!(w.buy("ada", json!({"most": 2, "cost": 1}))["written"], false, "the person still gets what was paid for");
    assert_eq!(w.state(), (0.0, 1.0), "and it counts");
    for n in ["ada", "sam"] {
        assert_eq!(w.no(n, json!({"most": 1})), "unwritten");
    }
    assert_eq!(w.ok("sam", "budgets.check", json!({"source": "shop"}))["allowed"], false);
    // time alone does not end it, not even a new month
    w.clock.advance(40 * DAY);
    assert_eq!(w.no("sam", json!({"most": 1})), "unwritten");
    w.clock.advance(-40 * DAY);
    let waiting = w.ok("root", "budgets.unwritten", json!({}))["unwritten"].clone();
    assert_eq!((waiting[0]["by"].clone(), waiting.to_string().contains("\"ada\"")), (json!("@test/shop"), false));
    assert_eq!(w.call("sam", "budgets.unwritten", json!({})).unwrap_err().category, Category::Denied);
    assert_eq!(w.call("sam", "budgets.release", json!({"id": waiting[0]["id"]})).unwrap_err().category, Category::Denied);
    // the book works again: the one it belongs to writes it down with the next call
    full.store(false, Ordering::SeqCst);
    assert_eq!(w.no("sam", json!({"most": 1})), "unwritten");
    w.buy("ada", json!({"most": 1, "cost": 1}));
    assert_eq!((w.state(), w.records("ada").len()), ((2.0, 0.0), 2));
    w.buy("sam", json!({"most": 1, "cost": 1}));
    // or an administrator lets go of it, and the money still counts, in its month only
    full.store(true, Ordering::SeqCst);
    w.buy("ada", json!({"most": 5, "cost": 5}));
    full.store(false, Ordering::SeqCst);
    let id = w.ok("root", "budgets.unwritten", json!({}))["unwritten"][0]["id"].clone();
    w.ok("root", "budgets.release", json!({"id": id}));
    assert_eq!((w.state(), w.no("sam", json!({"most": 3}))), ((3.0, 5.0), "not_enough".into()));
    assert_eq!(w.ok("root", "budgets.unwritten", json!({}))["unwritten"][0]["stops"], false);
    w.buy("sam", json!({"most": 1, "cost": 1}));
    // a limit for a day counts it on its own day, not on the next
    let day = w.limit(json!({"period": "day"}))["id"].clone();
    let of_day = || w.ok("root", "budgets.list", json!({}))["budgets"].as_array().unwrap().iter().find(|b| b["id"] == day).unwrap()["held"].clone();
    assert_eq!(of_day(), 5.0);
    w.clock.advance(DAY);
    assert_eq!(of_day(), 0.0);
    w.ok("root", "budgets.remove", json!({"id": day}));
    assert_eq!(w.state(), (4.0, 5.0));
    w.clock.advance(30 * DAY);
    assert_eq!(w.state(), (0.0, 0.0));
}

/// Usage as it is, with a book that can be full.
struct Full(Arc<AtomicBool>);
impl Plugin for Full {
    fn manifest(&self) -> Manifest {
        Usage.manifest()
    }
    fn bind(&self, b: &mut Bindings) {
        Usage.bind(b);
        let full = self.0.clone();
        b.op("usage.record", move |tx, i| {
            if full.load(Ordering::SeqCst) {
                // half written, then broken: nothing of it may stay
                nuah_usage::record(tx, &i)?;
                return Err(Error::internal("the book is full"));
            }
            nuah_usage::record(tx, &i)
        });
    }
}

#[test]
fn limits_that_may_not_write_to_the_book_stop_the_work_before_it_costs() {
    let dir = Dir::new();
    let w = start(&dir, NOW, None, both(), |p| p.grants.get_mut("@nuah/budgets").unwrap().retain(|g| !g.starts_with("call:")));
    let e = w.call("ada", "shop.buy", json!({"most": 1})).unwrap_err();
    assert_eq!((e.reason.as_deref(), w.sold.load(Ordering::SeqCst)), (Some("shop.budget_unknown"), 0));
}

#[test]
fn a_person_cannot_keep_money_aside_or_settle_for_a_plugin() {
    let dir = Dir::new();
    let w = start(&dir, NOW, None, both(), |_| {});
    for (op, i) in [("budgets.reserve", json!({"source": "shop"})), ("budgets.settle", json!({"id": "x"})), ("budgets.price.list", json!({}))] {
        for n in ["ada", "sam"] {
            assert_eq!(w.call(n, op, i.clone()).unwrap_err().category, Category::Denied, "{op}");
        }
    }
}

#[test]
fn it_works_with_usage_alone_and_with_neither() {
    let dir = Dir::new();
    let w = start(&dir, NOW, None, vec![Arc::new(Usage)], |_| {});
    assert_eq!(w.buy("ada", json!({"most": 2, "end": "lost", "at": "t1"}))["written"], true);
    let r = &w.records("ada")[0];
    assert_eq!((&r["cost"]["amount"], &r["estimated"], &r["what"], &r["item"]["id"]), (&json!(2.0), &json!(true), &json!("apple"), &json!("t1")));
    let dir = Dir::new();
    let w = start(&dir, NOW, None, vec![], |_| {});
    assert_eq!((w.buy("ada", json!({"most": 2, "cost": 2}))["written"].clone(), w.sold.load(Ordering::SeqCst)), (json!(false), 1));
}

/// The real limits, whose `budgets.settle` fails for as long as the test says so.
struct Stuck(Arc<AtomicBool>);
impl Plugin for Stuck {
    fn manifest(&self) -> Manifest {
        let mut m = Budgets.manifest();
        m.operations.get_mut("budgets.settle").unwrap().output = json!({"type": "object"});
        m
    }
    fn bind(&self, b: &mut Bindings) {
        Budgets.bind(b);
        let stuck = self.0.clone();
        b.op("budgets.settle", move |_, _| if stuck.load(Ordering::SeqCst) { Err(Error::internal("the disk is full")) } else { Ok(json!({"settled": false})) });
    }
}

#[test]
fn what_could_not_be_settled_after_three_tries_goes_on_counting_too() {
    let dir = Dir::new();
    let stuck = Arc::new(AtomicBool::new(true));
    let w = start(&dir, NOW, None, vec![Arc::new(Usage), Arc::new(Stuck(stuck))], |_| {});
    w.limit(json!({}));
    assert_eq!(w.buy("ada", json!({"most": 8, "cost": 2}))["written"], false, "what was paid for is still handed over");
    w.clock.advance(16 * 60_000);
    assert_eq!((w.state(), w.no("sam", json!({"most": 3}))), ((0.0, 8.0), "not_enough".into()), "the whole of it: what it really was is not known here");
    let open = w.ok("root", "budgets.unwritten", json!({}))["unwritten"][0].clone();
    assert_eq!((&open["why"], &open["stops"]), (&json!("never_settled"), &json!(false)));
}

#[test]
fn a_price_for_one_counts_for_each_of_them() {
    let dir = Dir::new();
    let w = start(&dir, NOW, None, both(), |_| {});
    w.limit(json!({}));
    w.ok("root", "budgets.price.set", json!({"source": "shop", "cost": {"amount": 3, "currency": "USD"}}));
    assert_eq!(w.no("ada", json!({"times": 4})), "not_enough");
    w.buy("ada", json!({"times": 3, "end": "lost"}));
    assert_eq!(w.state(), (9.0, 0.0));
}
