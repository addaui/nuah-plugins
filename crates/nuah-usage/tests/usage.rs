// SPDX-License-Identifier: Apache-2.0
//! What a printer used and cost, seen by who may see it, and limits that stop it. There is no AI here and no plugin but these.
use nuah_actions::Actions;
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_triggers::Triggers;
use nuah_usage::{Budgets, Usage};
use serde_json::{json, Value};
use std::sync::{Arc, Barrier, Mutex};

const DAY: i64 = 86_400_000;
/// 30 December 2026, noon in UTC: two days before a new month.
const NOW: i64 = 20_817 * DAY + DAY / 2;

/// A made-up printer: it writes down pages, and asks before it spends in each of the ways there are.
struct Printer(Option<Arc<Barrier>>);
impl Printer {
    fn page(source: &str, cost: &Value) -> Value {
        json!({"source": source, "what": "A4", "units": {"pages": 1}, "cost": cost})
    }
    fn asked(barrier: &Option<Arc<Barrier>>) {
        if let Some(b) = barrier {
            b.wait();
        }
    }
}
impl Plugin for Printer {
    fn manifest(&self) -> Manifest {
        let input = json!({"type": "object"});
        serde_json::from_value(json!({"id": "@test/printer", "version": "1.0.0", "namespaces": ["printer"],
            "permissions": {"printer.use": {"default": ["member"]}},
            "imports": {"usage": {"plugin": "@nuah/usage", "version": "^0.1", "operations": ["usage.record"], "optional": true},
                "budgets": {"plugin": "@nuah/budgets", "version": "^0.1", "operations": ["budgets.check", "budgets.reserve", "budgets.settle"], "optional": true}},
            "operations": {
                "printer.print": {"kind": "command", "permission": "printer.use", "input": input},
                "printer.asks": {"kind": "outbound", "permission": "printer.use", "input": input},
                "printer.reserves": {"kind": "outbound", "permission": "printer.use", "input": input},
                "printer.forgets": {"kind": "outbound", "permission": "printer.use", "input": input, "hooks": {"before": {"veto": true}}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("printer.print", |tx, i| match tx.provider("usage") {
            Some(_) => tx.import("usage", "usage.record", i),
            None => Ok(json!({})),
        });
        let gate = self.0.clone();
        b.outbound("printer.asks", move |cx, i| {
            // no limits installed is a yes; limits that cannot answer are not
            if cx.provider("budgets").is_some() {
                let said = cx.import("budgets", "budgets.check", json!({"source": "printer", "cost": i["cost"]}))?;
                if said["allowed"] != true {
                    return Ok(json!({"printed": false, "why": said["reason"]}));
                }
            }
            Printer::asked(&gate);
            cx.import("usage", "usage.record", Printer::page("printer", &i["cost"]))?;
            Ok(json!({"printed": true}))
        });
        let gate = self.0.clone();
        b.outbound("printer.reserves", move |cx, i| {
            Printer::asked(&gate);
            let kept = cx.call_as_self("budgets.reserve", json!({"source": "printer", "cost": i["cost"]}))?;
            if kept["allowed"] != true {
                return Ok(json!({"printed": false, "why": kept["reason"]}));
            }
            if i["lost"] != true {
                cx.call_as_self("usage.record", Printer::page("printer", &i["cost"]))?;
                cx.call_as_self("budgets.settle", json!({"id": kept["id"]}))?;
            }
            Ok(json!({"printed": true, "hold": kept["id"]}))
        });
        b.outbound("printer.forgets", |_, _| Ok(json!({"printed": true})));
    }
}

/// Sign-in that knows everybody.
struct Door;
impl Auth for Door {
    fn name(&self) -> &str {
        "door"
    }
    fn authenticate(&self, _: &dyn DbRead, c: &str, _: Millis) -> Result<Option<Identity>> {
        Ok(Some(who(c)))
    }
    fn person(&self, _: &dyn DbRead, s: &str) -> Result<Option<Identity>> {
        Ok(Some(who(s)))
    }
}
impl Plugin for Door {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/door", "version": "1", "fills": "auth"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Auth(Arc::new(Door))))
    }
}

/// Something a rule can do: it keeps what it was told.
#[derive(Clone, Default)]
struct Bell(Arc<Mutex<Vec<String>>>);
impl Plugin for Bell {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/bell", "version": "1", "namespaces": ["bell"], "requires": {"extension_points": ["actions.action@^1"]},
            "permissions": {"bell.use": {"default": ["member"]}},
            "provides": [{"extension_point": "actions.action", "operations": ["bell.ring"], "data": {"actions": [{"id": "bell.ring", "operation": "bell.ring", "title": "Ring", "fields": [{"name": "text", "title": "Words", "type": "text"}]}]}}],
            "operations": {"bell.ring": {"kind": "command", "permission": "bell.use", "input": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("actions.action", |_, _| Ok(json!({})));
        let heard = self.0.clone();
        b.op("bell.ring", move |tx, i| {
            heard.lock().unwrap().push(format!("{}: {}", tx.who().subject, i["text"].as_str().unwrap()));
            Ok(json!({}))
        });
    }
}

/// Budgets as declared, with code that cannot answer.
struct Broken;
impl Plugin for Broken {
    fn manifest(&self) -> Manifest {
        Budgets.manifest()
    }
    fn bind(&self, b: &mut Bindings) {
        Budgets.bind(b);
        b.op("budgets.check", |_, _| Err(Error::internal("cannot count")));
        b.before("budgets.guard", |_, _, _| Err(Error::internal("cannot count")));
    }
}

struct Data(std::path::PathBuf);
impl Data {
    fn new() -> Data {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("nuah-usage-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Data(dir)
    }
}
impl Drop for Data {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct World {
    core: Core,
    clock: Arc<FixedClock>,
    _data: Arc<Data>,
}
fn who(n: &str) -> Identity {
    Identity::new(n, n, if n == "root" { &["admin", "member"] } else { &["member"] })
}
/// Every plugin given, with all it asks for.
fn start(data: &Arc<Data>, more: Vec<Arc<dyn Plugin>>, change: impl Fn(&mut Profile)) -> World {
    let clock = FixedClock::at(NOW);
    let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterSqlite), Arc::new(Door), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds)];
    all.extend(more);
    let cards: Vec<Manifest> = all.iter().map(|p| p.manifest()).collect();
    let mut p = Profile { name: "test".into(), enabled: cards.iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    p.enabled.sort();
    for m in &cards {
        p.grants.insert(m.id.clone(), asks(m, cards.iter()).into_iter().map(|a| a.grant).collect());
    }
    p.settings.insert("@nuah/db-sqlite".into(), json!({"path": data.0.join("data.db")}));
    if p.enabled.iter().any(|e| e == "@nuah/budgets") {
        p.permissions.insert("budgets.reserve".into(), vec!["plugin:@test/printer".into()]);
    }
    if p.enabled.iter().any(|e| e == "@nuah/usage") {
        p.permissions.insert("usage.record".into(), vec!["member".into(), "plugin:@test/printer".into()]);
    }
    change(&mut p);
    let core = Core::start(&Distribution { name: "test".into(), catalog: Catalog(all), profile: p }).unwrap_or_else(|e| panic!("{e:#?}"));
    World { core, clock, _data: data.clone() }
}
fn plain(more: Vec<Arc<dyn Plugin>>) -> World {
    start(&Arc::new(Data::new()), more, |_| {})
}
fn whole() -> World {
    plain(vec![Arc::new(Usage), Arc::new(Budgets), Arc::new(Printer(None))])
}
fn racing(n: usize) -> World {
    plain(vec![Arc::new(Usage), Arc::new(Budgets), Arc::new(Printer(Some(Arc::new(Barrier::new(n)))))])
}
fn usd(n: f64) -> Value {
    json!({"amount": n, "currency": "USD"})
}
fn pages(n: i64, cost: f64) -> Value {
    json!({"source": "printer", "what": "A4", "units": {"pages": n}, "cost": usd(cost)})
}
fn ever(more: Value) -> Value {
    let mut i = json!({"from": 0, "to": NOW + 400 * DAY});
    i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    i
}
impl World {
    fn call(&self, n: &str, op: &str, i: Value) -> Result<Value> {
        self.core.call_as(&who(n), op, i, None).map(|r| r.output)
    }
    fn ok(&self, n: &str, op: &str, i: Value) -> Value {
        self.call(n, op, i).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    fn used(&self, n: &str, i: Value) {
        self.ok(n, "usage.record", i);
        while self.core.drain_listeners().unwrap() > 0 {}
    }
    fn limit(&self, more: Value) -> Value {
        let mut i = json!({"period": "month", "amount": 100, "currency": "USD", "stop": true});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.ok("root", "budgets.set", i)
    }
    fn allowed(&self, n: &str, i: Value) -> bool {
        self.ok(n, "budgets.check", i)["allowed"].as_bool().unwrap()
    }
    fn totals(&self, n: &str) -> Value {
        self.ok(n, "usage.summary", ever(json!({"by": "source"})))["totals"].clone()
    }
    /// The events of a kind so far, as (who hears it, what it says).
    fn told(&self, kind: &str) -> Vec<(String, Value)> {
        let mut out = vec![];
        for n in ["ada", "sam", "root"] {
            let heard = self.core.pulse(&who(n), Some("c0"), 1000).unwrap().events;
            out.extend(heard.into_iter().filter(|e| e.kind == kind).map(|e| (n.to_string(), e.data)));
        }
        out
    }
}

#[test]
fn a_person_sees_the_pages_a_printer_wrote_down() {
    let w = plain(vec![Arc::new(Usage), Arc::new(Printer(None))]);
    w.ok("ada", "printer.print", pages(3, 0.25));
    w.ok("ada", "printer.print", json!({"source": "printer", "what": "A4", "units": {"pages": 2}, "item": {"type": "notes.note", "id": "7"}, "ok": false}));
    let got = w.ok("ada", "usage.summary", ever(json!({"by": "what"})));
    assert_eq!(got["rows"], json!([
        {"key": "A4", "currency": null, "cost": null, "count": 1, "failed": 1, "units": {"pages": 2}},
        {"key": "A4", "currency": "USD", "cost": 0.25, "count": 1, "failed": 0, "units": {"pages": 3}}]), "no price is not a price of zero");
    let list = w.ok("ada", "usage.list", ever(json!({})));
    let names: Vec<_> = list["records"].as_array().unwrap().iter().map(|r| (r["person"].clone(), r["at"].clone())).collect();
    assert_eq!(names, [(json!("ada"), json!(NOW)), (json!("ada"), json!(NOW))]);
}

#[test]
fn another_person_sees_neither_the_use_nor_a_total_that_tells_it() {
    let w = whole();
    w.limit(json!({"amount": 10}));
    let theirs = w.limit(json!({"person": "ada", "amount": 50}))["id"].clone();
    w.used("ada", json!({"source": "printer", "what": "A4", "units": {"pages": 40}, "cost": usd(4.0), "shared": true}));
    w.used("sam", pages(1, 1.0));
    assert_eq!(w.totals("sam")[0]["cost"], 1.0);
    let ask = ever(json!({"by": "person", "filter": {"person": "ada"}}));
    assert_eq!(w.ok("sam", "usage.summary", ask)["rows"], json!([]));
    assert_eq!(w.ok("sam", "usage.list", ever(json!({})))["records"].as_array().unwrap().len(), 1);
    // the shared limit says that it is there and not yet stopping, and no number that less his own is hers
    let seen = w.ok("sam", "budgets.status", json!({}));
    let seen = seen["budgets"].as_array().unwrap();
    assert_eq!((seen.len(), &seen[0]["stopped"], &seen[0]["spent"], &seen[0]["held"]), (1, &json!(false), &Value::Null, &Value::Null));
    assert_ne!(seen[0]["id"], theirs);
    // asking with one amount after another finds nothing either
    for n in [1.0, 5.0, 5.1, 500.0] {
        assert!(w.allowed("sam", json!({"source": "printer", "cost": usd(n)})), "{n}");
    }
    for (op, i) in [("budgets.list", json!({})), ("budgets.reserve", json!({"source": "printer", "cost": usd(5.1)})), ("budgets.set", json!({"period": "day", "amount": 1, "currency": "USD"})), ("budgets.lift", json!({"id": theirs})), ("budgets.remove", json!({"id": theirs}))] {
        assert_eq!(w.call("sam", op, i).unwrap_err().category, Category::Denied, "{op}");
    }
    assert_eq!(w.told("usage.recorded").iter().filter(|(n, d)| n != d["person"].as_str().unwrap()).count(), 0);
}

#[test]
fn what_it_was_used_on_is_told_to_its_person_only() {
    let w = plain(vec![Arc::new(Usage)]);
    w.used("ada", json!({"source": "speak", "what": "voice", "units": {"letters": 9}, "shared": true, "item": {"type": "files.file", "id": "f-7"}}));
    let list = |n: &str| w.ok(n, "usage.list", ever(json!({})));
    let by_item = |n: &str| w.ok(n, "usage.summary", ever(json!({"by": "item"})));
    assert!(list("ada").to_string().contains("f-7") && by_item("ada").to_string().contains("f-7"));
    assert_eq!(list("root")["records"].as_array().unwrap().len(), 1);
    assert!(!list("root").to_string().contains("f-7") && !by_item("root").to_string().contains("f-7"));
}

#[test]
fn who_looks_after_it_sees_what_is_shared_and_nothing_private() {
    let w = plain(vec![Arc::new(Usage)]);
    w.used("ada", json!({"source": "printer", "what": "A4", "units": {"pages": 1}, "cost": usd(2.0), "shared": true}));
    w.used("ada", pages(1, 7.0));
    w.used("root", pages(1, 0.5));
    assert_eq!((w.totals("root")[0]["cost"].clone(), w.totals("ada")[0]["cost"].clone()), (json!(2.5), json!(9.0)));
}

#[test]
fn money_of_two_currencies_is_never_added_and_sums_are_exact() {
    let w = whole();
    for _ in 0..10 {
        w.used("ada", pages(1, 0.1));
    }
    w.used("ada", json!({"source": "printer", "what": "A4", "units": {}, "cost": {"amount": 5, "currency": "eur"}}));
    let t = w.totals("ada");
    assert_eq!((&t[0]["currency"], &t[0]["cost"], &t[1]["currency"], &t[1]["cost"]), (&json!("EUR"), &json!(5.0), &json!("USD"), &json!(1.0)));
    w.limit(json!({"amount": 1, "currency": "eur"}));
    assert!(w.allowed("ada", json!({"source": "printer", "cost": usd(1.0)})), "another currency is another limit");
    assert!(!w.allowed("ada", json!({"source": "printer", "cost": {"currency": "EUR"}})));
    assert!(!w.allowed("ada", json!({"source": "printer"})), "a cost nobody knows may be in any currency");
    assert!(w.allowed("ada", json!({"source": "printer", "cost": {"amount": 0, "currency": "EUR"}})), "what is free is never stopped");
}

#[test]
fn nobody_writes_for_another_and_words_that_do_not_belong_are_refused() {
    let w = whole();
    for (k, v) in [("person", json!("sam")), ("by", json!("@test/printer")), ("at", json!(1)), ("prompt", json!("Dear diary"))] {
        let mut i = pages(1, 1.0);
        i[k] = v;
        assert_eq!(w.call("ada", "usage.record", i).unwrap_err().category, Category::Invalid, "{k}");
    }
    for (k, v) in [("what", json!("two\nlines")), ("what", json!("x".repeat(121))), ("units", json!({"pages": -1})), ("units", json!({"u".repeat(41): 1})), ("cost", usd(-5.0))] {
        let mut i = pages(1, 1.0);
        i[k] = v;
        assert_eq!(w.call("ada", "usage.record", i).unwrap_err().category, Category::Invalid, "{k}");
    }
    // a plugin that writes as itself writes for the person who asked it, and that shows
    w.ok("ada", "printer.reserves", json!({"cost": usd(1.0)}));
    let r = w.ok("ada", "usage.list", ever(json!({})))["records"][0].clone();
    assert_eq!((&r["person"], &r["by"]), (&json!("ada"), &json!("@test/printer")));
    assert_eq!(w.totals("sam"), json!([]));
    // the plugin's role is what makes that count, not the name of who calls
    let mut fake = Identity::new("eve", "eve", &["member"]);
    fake.acting_for = Some("ada".into());
    w.core.call_as(&fake, "usage.record", pages(1, 50.0), None).unwrap();
    assert_eq!(w.totals("ada")[0]["cost"], 1.0);
}

/// The profile can leave writing to the plugins alone; then no person can fill a shared limit by hand.
#[test]
fn writing_can_be_left_to_plugins() {
    let w = start(&Arc::new(Data::new()), vec![Arc::new(Usage), Arc::new(Budgets), Arc::new(Printer(None))], |p| {
        p.permissions.insert("usage.record".into(), vec!["plugin:@test/printer".into()]);
    });
    assert_eq!(w.call("ada", "usage.record", pages(1, 1.0)).unwrap_err().category, Category::Denied);
    w.ok("ada", "printer.reserves", json!({"cost": usd(1.0)}));
    assert_eq!(w.totals("ada")[0]["cost"], 1.0);
}

#[test]
fn pages_of_the_list_miss_none_and_repeat_none() {
    let w = plain(vec![Arc::new(Usage)]);
    for n in 0..12 {
        w.used(["ada", "root"][n % 2], json!({"source": "printer", "what": "A4", "units": {"n": n}, "shared": true}));
        if n % 5 == 4 { w.clock.advance(1000); }
    }
    for limit in [1, 5, 12] {
        let (mut seen, mut ask) = (vec![], ever(json!({"limit": limit})));
        loop {
            let got = w.ok("root", "usage.list", ask.clone());
            seen.extend(got["records"].as_array().unwrap().iter().map(|r| (std::cmp::Reverse(r["at"].as_i64().unwrap()), r["units"]["n"].as_i64().unwrap())));
            if got["next"].is_null() { break; }
            ask["before"] = got["next"].clone();
        }
        assert!(seen.windows(2).all(|p| p[0].0 <= p[1].0), "newest first");
        let mut ns: Vec<_> = seen.iter().map(|s| s.1).collect();
        ns.sort();
        assert_eq!(ns, (0..12).collect::<Vec<_>>(), "{limit}");
    }
}

#[test]
fn a_limit_stops_whom_it_covers_until_it_is_lifted_or_the_month_ends() {
    let w = whole();
    w.limit(json!({"person": "ada", "source": "printer", "amount": 5}));
    w.used("ada", pages(1, 4.0));
    let ask = |n: f64| json!({"source": "printer", "cost": usd(n)});
    assert!(w.allowed("ada", ask(1.0)) && !w.allowed("ada", ask(1.01)), "your own limit is weighed to the cent");
    w.used("ada", pages(1, 1.0));
    let no = w.ok("ada", "budgets.check", json!({"source": "printer"}));
    assert_eq!(no, json!({"allowed": false, "reason": "Your limit of 5.00 USD a month is used up"}));
    assert!(w.allowed("sam", ask(9.0)) && w.allowed("ada", json!({"source": "scanner", "cost": usd(9.0)})));
    let b = w.ok("ada", "budgets.status", json!({}))["budgets"][0].clone();
    assert_eq!((&b["spent"], &b["stopped"]), (&json!(5.0), &json!(true)));
    w.ok("root", "budgets.lift", json!({"id": b["id"]}));
    assert!(w.allowed("ada", ask(9.0)));
    // the new month has a count of its own, and the lift does not reach into it
    w.clock.advance(2 * DAY);
    w.used("ada", pages(1, 5.0));
    assert!(!w.allowed("ada", ask(1.0)));
    w.ok("root", "budgets.remove", json!({"id": b["id"]}));
    assert!(w.allowed("ada", ask(9.0)));
}

/// Let through until this evening, and tomorrow the limit of the month stops again.
#[test]
fn a_limit_can_be_let_through_for_less_than_its_period() {
    let w = whole();
    let ask = || json!({"source": "printer", "cost": usd(1.0)});
    let id = w.limit(json!({"amount": 5}))["id"].clone();
    w.used("ada", pages(1, 5.0));
    let (today, month) = (NOW + DAY / 2, NOW + DAY / 2 + DAY);
    for until in [0, NOW, month + 1] {
        assert_eq!(w.call("root", "budgets.lift", json!({"id": id, "until": until})).unwrap_err().category, Category::Invalid, "{until}");
    }
    assert!(!w.allowed("ada", ask()), "a time that was refused lets nothing through");
    let b = w.ok("root", "budgets.lift", json!({"id": id, "until": today}));
    assert_eq!((&b["lifted"], &b["lifted_until"], &b["stopped"]), (&json!(true), &json!(today), &json!(false)));
    assert!(w.allowed("ada", ask()));
    // setting it again does not make it longer
    assert_eq!(w.limit(json!({"amount": 5}))["lifted_until"], today);
    w.clock.advance(DAY / 2 - 1);
    assert!(w.allowed("ada", ask()));
    w.clock.advance(1);
    assert!(!w.allowed("ada", ask()), "the day is over");
    let b = w.ok("root", "budgets.list", json!({}))["budgets"][0].clone();
    assert_eq!((&b["lifted"], &b["lifted_until"], &b["stopped"]), (&json!(false), &Value::Null, &json!(true)));
    // without an end it is for the whole period, as ever, also after one that had an end
    let b = w.ok("root", "budgets.lift", json!({"id": id}));
    assert_eq!((&b["lifted"], &b["lifted_until"]), (&json!(true), &json!(month)));
    w.clock.advance(DAY - 1);
    assert!(w.allowed("ada", ask()));
}

/// Who hears of it has no roles and can ask nothing, so the event says all of it.
#[test]
fn a_limit_that_is_reached_says_whose_it_is_and_what_for() {
    let w = whole();
    let item = json!({"type": "printers.printer", "id": "p-1"});
    w.limit(json!({"amount": 10}));
    w.limit(json!({"person": "ada", "source": "printer", "what": "A4", "item": item, "amount": 10}));
    let mut page = pages(1, 9.0);
    page["item"] = item.clone();
    w.used("ada", page);
    let told: Vec<(String, Value)> = w.told("budgets.reached").iter().map(|(n, d)| (n.clone(), json!([d["person"], d["source"], d["what"], d["item"]]))).collect();
    let (own, all) = (json!(["ada", "printer", "A4", item]), json!([null, null, null, null]));
    assert_eq!((told.len(), told.iter().filter(|t| t.1 == own).count(), told.iter().filter(|t| t.1 == all).count()), (3, 2, 1), "{told:?}");
    assert!(told.iter().any(|t| t.0 == "ada" && t.1 == own));
}

/// One connection can be used for more than one thing.
#[test]
fn a_limit_on_one_item_can_count_every_source_that_spends_on_it() {
    let w = whole();
    let item = json!({"type": "printers.printer", "id": "p-1"});
    w.limit(json!({"item": item, "amount": 5}));
    assert_eq!(w.call("root", "budgets.set", json!({"what": "A4", "period": "day", "amount": 1, "currency": "USD"})).unwrap_err().category, Category::Invalid, "a kind of use means something only in its source");
    for source in ["printer", "scanner"] {
        w.used("ada", json!({"source": source, "what": "A4", "units": {}, "cost": usd(2.0), "item": item}));
    }
    w.used("ada", pages(1, 50.0));
    assert_eq!(w.ok("root", "budgets.list", json!({}))["budgets"][0]["spent"], 4.0);
    assert!(w.allowed("ada", json!({"source": "copier", "what": "A4", "item": item})));
    w.used("ada", json!({"source": "scanner", "what": "A4", "units": {}, "cost": usd(1.0), "item": item}));
    assert!(!w.allowed("ada", json!({"source": "copier", "what": "A4", "item": item})));
    assert!(w.allowed("ada", json!({"source": "copier", "what": "A4"})));
}

/// Looking with the kind of use named, before it is known what it will be spent on.
#[test]
fn a_look_that_names_its_kind_is_not_stopped_by_a_limit_on_another_thing() {
    let w = whole();
    let item = json!({"type": "printers.printer", "id": "p-1"});
    w.limit(json!({"source": "printer", "item": item, "amount": 5}));
    let mut page = pages(1, 5.0);
    page["item"] = item.clone();
    w.used("ada", page);
    assert!(!w.allowed("ada", json!({"source": "printer"})), "it might be that one");
    assert!(w.allowed("ada", json!({"source": "printer", "what": "A4"})));
    assert!(!w.allowed("ada", json!({"source": "printer", "what": "A4", "item": item})));
    w.limit(json!({"source": "printer", "what": "A4", "amount": 5}));
    assert!(!w.allowed("ada", json!({"source": "printer", "what": "A4"})));
    assert!(w.allowed("ada", json!({"source": "printer", "what": "A3"})));
}

#[test]
fn a_limit_warns_at_80_and_at_100_once_in_a_period() {
    let w = whole();
    w.limit(json!({"amount": 10, "stop": false}));
    let steps = |w: &World| w.told("budgets.reached").iter().map(|(n, d)| (n.clone(), d["percent"].as_i64().unwrap())).collect::<Vec<_>>();
    w.used("ada", pages(1, 7.9));
    assert_eq!(steps(&w), []);
    w.used("ada", pages(1, 0.1));
    w.used("ada", pages(1, 0.1));
    assert_eq!(steps(&w), [("root".to_string(), 80)], "who set it hears it; the shared total is not for ada");
    w.used("ada", pages(1, 5.0));
    w.used("ada", pages(1, 5.0));
    assert_eq!(steps(&w), [("root".to_string(), 80), ("root".to_string(), 100)]);
    assert!(w.allowed("ada", json!({"source": "printer"})), "it only warns");
    w.clock.advance(2 * DAY);
    w.used("ada", pages(1, 11.0));
    assert_eq!(steps(&w).len(), 3, "the next month warns again");
    w.limit(json!({"person": "ada", "period": "day", "amount": 1}));
    w.used("ada", pages(1, 1.0));
    assert_eq!(steps(&w).iter().filter(|(n, _)| n == "ada").count(), 1, "your own limit you hear of too");
}

fn both(w: &World, op: &'static str, cost: f64) -> usize {
    let runs: Vec<_> = (0..2)
        .map(|_| {
            let core = w.core.clone();
            std::thread::spawn(move || core.call_as(&who("ada"), op, json!({"cost": usd(cost)}), None).unwrap().output["printed"] == true)
        })
        .collect();
    runs.into_iter().map(|r| r.join().unwrap()).filter(|p| *p).count()
}

/// 99 of 100 spent and two calls of 1 at once. Asking alone lets both through; keeping aside lets exactly one.
#[test]
fn asking_at_once_may_pass_the_limit_and_keeping_aside_never_does() {
    let w = racing(2);
    w.limit(json!({"person": "ada"}));
    w.used("ada", pages(1, 99.0));
    assert_eq!(both(&w, "printer.asks", 1.0), 2);
    assert_eq!(w.totals("ada")[0]["cost"], 101.0);
    for _ in 0..20 {
        let w = racing(2);
        w.limit(json!({}));
        w.used("ada", pages(1, 99.0));
        assert_eq!(both(&w, "printer.reserves", 1.0), 1);
        assert_eq!(w.totals("ada")[0]["cost"], 100.0);
    }
}

#[test]
fn money_kept_aside_counts_until_it_is_settled() {
    let w = whole();
    w.limit(json!({"person": "ada", "amount": 10}));
    let hold = w.ok("ada", "printer.reserves", json!({"cost": usd(8.0), "lost": true}))["hold"].clone();
    let b = w.ok("ada", "budgets.status", json!({}))["budgets"][0].clone();
    assert_eq!((&b["spent"], &b["held"]), (&json!(0.0), &json!(8.0)));
    assert!(!w.allowed("ada", json!({"source": "printer", "cost": usd(3.0)})));
    assert_eq!(w.ok("ada", "printer.reserves", json!({"cost": usd(3.0)}))["printed"], false);
    assert_eq!(w.call("ada", "budgets.settle", json!({"id": hold})).unwrap_err().category, Category::Denied, "only who kept it gives it back");
    // its time is over and nobody said how it ended: it was most likely paid
    w.clock.advance(16 * 60_000);
    assert_eq!(w.ok("ada", "printer.reserves", json!({"cost": usd(3.0)}))["printed"], false);
    assert_eq!(w.ok("ada", "printer.reserves", json!({"cost": usd(2.0)}))["printed"], true);
}

#[test]
fn without_budgets_work_goes_on_and_with_budgets_that_cannot_answer_it_stops() {
    let i = || json!({"cost": usd(1.0)});
    let w = plain(vec![Arc::new(Usage), Arc::new(Printer(None))]);
    assert_eq!(w.ok("ada", "printer.asks", i())["printed"], true);
    let w = plain(vec![Arc::new(Usage), Arc::new(Broken), Arc::new(Printer(None))]);
    assert!(w.call("ada", "printer.asks", i()).is_err());
    assert_eq!(w.totals("ada"), json!([]), "and nothing was spent");
    assert!(w.call("ada", "printer.forgets", json!({})).is_err(), "a guard that cannot count stops the work too");
    // and the printer needs neither of them
    let w = plain(vec![Arc::new(Printer(None))]);
    w.ok("ada", "printer.print", pages(1, 1.0));
}

/// A caller that forgets to ask is asked for by the Core, and taking the guard away stops the work instead of freeing it.
#[test]
fn a_spender_that_forgets_to_ask_is_stopped_all_the_same() {
    let data = Arc::new(Data::new());
    let must = |p: &mut Profile| {
        p.protections = serde_json::from_value(json!({"spending": {"revision": 1, "operations": ["printer.forgets"], "stage": "before", "providers": ["@nuah/budgets"]}})).unwrap();
    };
    let w = start(&data, vec![Arc::new(Usage), Arc::new(Budgets), Arc::new(Printer(None))], must);
    let id = w.limit(json!({"source": "printer", "amount": 1}))["id"].clone();
    assert_eq!(w.ok("ada", "printer.forgets", json!({}))["printed"], true);
    w.used("sam", pages(1, 1.0));
    let e = w.call("ada", "printer.forgets", json!({})).unwrap_err();
    assert_eq!((e.category, e.reason.as_deref()), (Category::Denied, Some("budgets.used_up")));
    w.ok("root", "budgets.lift", json!({"id": id}));
    w.ok("ada", "printer.forgets", json!({}));
    drop(w);
    let w = start(&data, vec![Arc::new(Usage), Arc::new(Printer(None))], |_| {});
    assert_eq!(w.call("ada", "printer.forgets", json!({})).unwrap_err().key, "kernel.protection_missing");
}

#[test]
fn a_limit_for_everybody_that_is_used_up_can_still_be_changed() {
    let w = whole();
    let id = w.limit(json!({"amount": 1}))["id"].clone();
    w.used("ada", pages(1, 2.0));
    assert!(!w.allowed("sam", json!({"source": "scanner"})));
    assert_eq!(w.limit(json!({"amount": 5}))["id"], id, "the same limit, not a second one");
    assert!(w.allowed("sam", json!({"source": "scanner"})));
    assert_eq!(w.ok("root", "budgets.list", json!({}))["budgets"][0]["spent"], 2.0);
}

/// How a warning reaches a person is their own rule; Budgets only says that it happened.
#[test]
fn a_rule_can_be_made_for_a_limit_that_is_reached() {
    let bell = Bell::default();
    let w = plain(vec![Arc::new(Usage), Arc::new(Budgets), Arc::new(Actions), Arc::new(Triggers), Arc::new(bell.clone())]);
    let _on = w.core.start_services().unwrap();
    for n in ["root", "ada"] {
        w.ok(n, "triggers.save", json!({"name": "Money", "event": "budgets.reached", "action": "bell.ring", "input": {"text": "{percent}% of {amount} {currency} for {what} of {person}"}}));
    }
    w.limit(json!({"person": "root", "source": "printer", "what": "A4", "amount": 10}));
    w.used("root", pages(1, 9.0));
    let from = std::time::Instant::now();
    while bell.0.lock().unwrap().is_empty() {
        assert!(from.elapsed().as_secs() < 20, "the rule did not run");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(*bell.0.lock().unwrap(), ["root: 80% of 10.0 USD for A4 of root"], "and only the rule of who set it");
}

#[test]
fn what_one_kept_aside_another_cannot_give_back() {
    let w = start(&Arc::new(Data::new()), vec![Arc::new(Usage), Arc::new(Budgets)], |p| {
        p.permissions.insert("budgets.reserve".into(), vec!["member".into()]);
        p.permissions.insert("usage.record".into(), vec!["member".into()]);
    });
    let id = w.ok("ada", "budgets.reserve", json!({"source": "printer", "cost": usd(1.0)}))["id"].clone();
    assert_eq!(w.ok("sam", "budgets.settle", json!({"id": id}))["settled"], false);
    assert_eq!(w.ok("ada", "budgets.settle", json!({"id": id}))["settled"], true);
}

/// A plugin that does as itself what it is told: a book-keeper, or the mover of an old book.
struct Clerk(&'static str, &'static str);
impl Plugin for Clerk {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": self.0, "version": "1.0.0", "namespaces": [self.1],
            "imports": {"usage": {"plugin": "@nuah/usage", "version": "^0.1", "operations": ["usage.record", "usage.correct", "usage.import"]},
                "budgets": {"plugin": "@nuah/budgets", "version": "^0.1", "operations": ["budgets.reserve", "budgets.settle"]}},
            "operations": {(format!("{}.do", self.1)): {"kind": "outbound", "signed_in": true, "input": {"type": "object"}}}})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.outbound(&format!("{}.do", self.1), |cx, i| cx.call_as_self(i["op"].as_str().unwrap(), i["input"].clone()));
    }
}
const CLERK: Clerk = Clerk("@test/clerk", "clerk");
const OTHER: Clerk = Clerk("@test/other", "other");
fn clerks(change: impl Fn(&mut Profile)) -> World {
    start(&Arc::new(Data::new()), vec![Arc::new(Usage), Arc::new(Budgets), Arc::new(CLERK), Arc::new(OTHER)], |p| {
        // nobody but the plugins, and those need nothing but their grants
        p.permissions.remove("budgets.reserve");
        p.permissions.insert("usage.record".into(), vec!["admin".into(), "member".into()]);
        change(p);
    })
}
impl World {
    fn clerk(&self, n: &str, op: &str, i: Value) -> Result<Value> {
        self.call(n, "clerk.do", json!({"op": op, "input": i}))
    }
    fn list(&self, n: &str) -> Vec<Value> {
        self.ok(n, "usage.list", ever(json!({})))["records"].as_array().unwrap().clone()
    }
    fn spent(&self) -> f64 {
        self.ok("root", "budgets.list", json!({}))["budgets"][0]["spent"].as_f64().unwrap()
    }
}

#[test]
fn a_correction_is_a_second_entry_and_counts_on_the_day_of_the_first() {
    let w = clerks(|_| {});
    w.limit(json!({"amount": 100}));
    let write = |cost: Value| {
        let mut i = json!({"source": "printer", "what": "A4", "units": {"pages": 3}, "item": {"type": "notes.note", "id": "7"}, "shared": true});
        if !cost.is_null() {
            i["cost"] = cost;
        }
        w.clerk("ada", "usage.record", i).unwrap()["id"].clone()
    };
    let first = write(usd(5.0));
    w.clock.advance(5 * DAY); // January
    let fix = |id: &Value, n: f64| w.clerk("sam", "usage.correct", json!({"id": id, "cost": usd(n)}));
    assert_eq!(fix(&first, 2.0).unwrap()["corrected"], true);
    assert_eq!(fix(&first, 2.0).unwrap(), json!({"corrected": false}), "saying it again writes nothing");
    assert_eq!(fix(&first, 2.5).unwrap()["corrected"], true);
    assert_eq!(w.spent(), 0.0, "January has nothing of it");
    let list = w.list("ada");
    let costs: std::collections::BTreeSet<String> = list.iter().map(|r| r["cost"]["amount"].to_string()).collect();
    assert_eq!(costs, ["5.0", "-3.0", "0.5"].map(String::from).into());
    let original = list.iter().find(|r| r["id"] == first).unwrap();
    assert_eq!((&original["cost"], original.get("corrects")), (&usd(5.0), None), "the first entry stays as it was");
    assert!(list.iter().filter(|r| r["id"] != first).all(|r| r["corrects"] == first && r["at"] == NOW && r["written"] == NOW + 5 * DAY && r["person"] == "ada"));
    let t = w.totals("ada");
    assert_eq!((&t[0]["cost"], &t[0]["count"], &t[0]["units"]["pages"]), (&json!(2.5), &json!(1), &json!(3)), "one use");
    w.clock.advance(-5 * DAY);
    assert_eq!(w.spent(), 2.5);

    // a price that comes later, also when it is that it cost nothing
    let late = write(Value::Null);
    assert_eq!(fix(&late, 0.0).unwrap()["corrected"], true);
    assert_eq!(fix(&late, 4.0).unwrap()["corrected"], true);
    assert_eq!(w.spent(), 6.5);
    let euro = w.clerk("ada", "usage.correct", json!({"id": first, "cost": {"amount": 1, "currency": "EUR"}}));
    assert_eq!(euro.unwrap_err().category, Category::Invalid);
    let second = w.list("ada").into_iter().find(|r| r["corrects"] == first).unwrap()["id"].clone();
    assert_eq!(fix(&second, 1.0).unwrap_err().category, Category::NotFound, "a correction is not corrected");
}

#[test]
fn who_may_not_correct_learns_nothing_and_changes_nothing() {
    let w = clerks(|_| {});
    let shared = w.clerk("ada", "usage.record", json!({"source": "printer", "what": "A4", "units": {}, "cost": usd(5.0), "shared": true})).unwrap()["id"].clone();
    let private = w.clerk("ada", "usage.record", pages(1, 5.0)).unwrap()["id"].clone();
    let fix = |id: &Value| json!({"id": id, "cost": usd(1.0)});
    // the plugin that did not write it, its own person, and an administrator for what is private
    for r in [w.call("sam", "other.do", json!({"op": "usage.correct", "input": fix(&shared)})), w.call("ada", "usage.correct", fix(&shared)), w.call("root", "usage.correct", fix(&private))] {
        let nobody = w.call("ada", "usage.correct", fix(&json!("nothing"))).unwrap_err();
        let e = r.unwrap_err();
        assert_eq!((e.category, e.message), (nobody.category, nobody.message));
    }
    assert_eq!(w.totals("ada")[0]["cost"], 10.0);
    w.ok("root", "usage.correct", fix(&shared));
    assert_eq!(w.totals("ada")[0]["cost"], 6.0);
}

#[test]
fn an_old_book_moves_with_its_time_and_its_people_and_can_be_moved_again() {
    let w = clerks(|p| {
        p.permissions.insert("usage.import".into(), vec!["plugin:@test/clerk".into(), "admin".into()]);
    });
    let item = json!({"type": "shop.till", "id": "t1"});
    w.limit(json!({"source": "printer", "item": item}));
    let old = |key: &str, at: i64, person: &str, cost: Value| {
        let mut e = json!({"key": key, "at": at, "person": person, "source": "printer", "what": "A4", "units": {"pages": 1}, "item": item, "shared": true});
        if !cost.is_null() {
            e["cost"] = cost;
        }
        e
    };
    let one = vec![old("1", NOW - 40 * DAY, "ada", usd(9.0)), old("2", NOW - DAY, "sam", usd(2.0)), old("3", NOW - DAY, "ada", Value::Null)];
    // cut off after the first two, then all of it, then once more
    assert_eq!(w.clerk("root", "usage.import", json!({"entries": one[..2]})).unwrap(), json!({"written": 2, "present": 0}));
    assert_eq!(w.clerk("root", "usage.import", json!({"entries": one})).unwrap(), json!({"written": 1, "present": 2}));
    assert_eq!(w.clerk("ada", "usage.import", json!({"entries": one})).unwrap(), json!({"written": 0, "present": 3}));
    let ada: Vec<_> = w.list("ada").iter().map(|r| (r["at"].as_i64().unwrap(), r["person"].clone(), r.get("cost").cloned())).collect();
    assert_eq!(ada, [(NOW - DAY, json!("ada"), None), (NOW - 40 * DAY, json!("ada"), Some(usd(9.0)))], "no price stays no price");
    assert_eq!((w.list("sam").len(), w.list("root").len()), (1, 3));
    assert_eq!(w.spent(), 2.0, "only what is of this month counts");
    assert_eq!(w.told("usage.recorded").len(), 0, "nobody is told of old entries");
    // one that is wrong stops its whole call
    let bad = json!({"entries": [old("4", NOW, "ada", usd(1.0)), old("5", NOW + 1, "ada", usd(1.0))]});
    assert_eq!(w.clerk("root", "usage.import", bad).unwrap_err().category, Category::Invalid);
    assert_eq!(w.list("root").len(), 3);
    // only the mover, and never a person
    let i = json!({"entries": [old("9", NOW, "ada", usd(1.0))]});
    assert_eq!(w.call("root", "other.do", json!({"op": "usage.import", "input": i})).unwrap_err().category, Category::Denied);
    assert_eq!(w.call("root", "usage.import", i.clone()).unwrap_err().category, Category::Denied, "not even with the permission");
    assert_eq!(clerks(|_| {}).clerk("root", "usage.import", i).unwrap_err().category, Category::Denied, "nobody is a mover until the operator says so");
}

#[test]
fn a_member_reads_no_limit_of_another_and_not_what_a_shared_one_is_for() {
    let w = clerks(|_| {});
    let till = |id: &str| json!({"type": "shop.till", "id": id});
    w.limit(json!({"person": "ada", "source": "printer", "item": till("of-ada")}));
    w.limit(json!({"source": "printer", "what": "A4", "item": till("of-all")}));
    w.clerk("ada", "usage.record", json!({"source": "printer", "what": "A4", "units": {}, "cost": usd(3.0), "item": till("of-all")})).unwrap();
    let seen = w.ok("sam", "budgets.status", json!({}));
    assert_eq!(seen["budgets"].as_array().unwrap().len(), 1);
    assert_eq!((&seen["budgets"][0]["item"], &seen["budgets"][0]["what"]), (&json!({"type": "shop.till"}), &json!("A4")));
    assert!(seen["budgets"][0].get("spent").is_none() && !seen.to_string().contains("of-a"), "{seen}");
    assert!(w.ok("ada", "budgets.status", json!({})).to_string().contains("of-ada"));
    assert_eq!(w.call("sam", "budgets.list", json!({})).unwrap_err().category, Category::Denied);
    let e = w.call("root", "budgets.set", json!({"what": "A4", "period": "day", "amount": 1, "currency": "USD"})).unwrap_err();
    assert_eq!(e.category, Category::Invalid, "a part of nothing in particular");
}

#[test]
fn a_plugin_settles_only_its_own_and_may_come_late() {
    let w = clerks(|_| {});
    w.limit(json!({"amount": 10}));
    let keep = || w.clerk("ada", "budgets.reserve", json!({"source": "printer", "what": "A4", "cost": usd(4.0)})).unwrap()["id"].clone();
    let id = keep();
    let done = json!({"id": id, "use": {"units": {"pages": 1}, "cost": usd(3.0)}});
    assert_eq!(w.call("ada", "other.do", json!({"op": "budgets.settle", "input": done})).unwrap(), json!({"settled": false}));
    assert_eq!(w.clerk("sam", "budgets.settle", done.clone()).unwrap_err().category, Category::Invalid, "not in the name of another");
    // its time is over, and others have reserved since: what it cost takes the place of the estimate, on the day it was spent, once
    w.clock.advance(DAY);
    let other = keep();
    let held = || w.ok("root", "budgets.list", json!({}))["budgets"][0]["held"].clone();
    assert_eq!(held(), 8.0);
    let end = w.clerk("ada", "budgets.settle", done.clone()).unwrap();
    assert_eq!((&end["settled"], &end["written"], &end["entry"]), (&json!(true), &json!(true), &w.list("ada")[0]["id"]));
    assert_eq!(w.clerk("ada", "budgets.settle", done).unwrap(), json!({"settled": false}));
    assert_eq!((w.spent(), held(), w.list("ada").len(), &w.list("ada")[0]["at"]), (3.0, json!(4.0), 1, &json!(NOW)));
    assert_eq!(w.clerk("ada", "budgets.settle", json!({"id": other})).unwrap(), json!({"settled": true}));
}

/// The guard sees an Operation and no part of it, so it leaves a limit on a part to who reserves. One on all of the source it knows.
#[test]
fn the_guard_does_not_stop_a_whole_source_for_a_part_of_it() {
    let w = whole();
    w.limit(json!({"source": "printer", "what": "A4", "amount": 1}));
    w.used("ada", pages(1, 1.0));
    w.ok("ada", "printer.forgets", json!({}));
    w.limit(json!({"source": "printer", "amount": 1}));
    assert_eq!(w.call("ada", "printer.forgets", json!({})).unwrap_err().reason.as_deref(), Some("budgets.used_up"));
}

#[test]
fn only_a_plugin_may_say_that_a_use_was_earlier() {
    let w = clerks(|_| {});
    let use_at = |at: i64| json!({"source": "printer", "what": "A4", "units": {}, "at": at});
    for n in ["ada", "root"] {
        assert_eq!(w.call(n, "usage.record", use_at(NOW - DAY)).unwrap_err().category, Category::Invalid, "{n}");
    }
    assert_eq!(w.clerk("ada", "usage.record", use_at(NOW + 1)).unwrap_err().category, Category::Invalid);
    w.clerk("ada", "usage.record", use_at(NOW - DAY)).unwrap();
    let e = w.list("ada")[0].clone();
    assert_eq!((&e["at"], &e["written"]), (&json!(NOW - DAY), &json!(NOW)));
}
