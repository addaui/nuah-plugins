// SPDX-License-Identifier: Apache-2.0
//! Connections of a made-up service, Notes, whose plugin only fills one point: a person sees and uses their own, nobody else's, the key is
//! never told, and nothing is left behind when a connect fails, a check is late or the service is switched off.
use nuah_adapters::*;
use nuah_connections::Connections;
use nuah_kernel::telemetry::{Level, LogAdapter, Record};
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

const KEY: &str = "s3cret-key-of-ada";
const NOW: i64 = 1_800_000_000_000;
const HOUR: i64 = 3_600_000;

/// What the made-up service does next.
#[derive(Default)]
struct Mood {
    /// What a check answers; an error when it is a text.
    check: Value,
    connect: Value,
    /// What it knows of a connection without asking anybody; an error when it is a text.
    state: Value,
    /// Its own removal fails.
    stuck: bool,
    /// A call to the service says it has begun, then waits to be let go.
    gate: Option<(Sender<()>, Receiver<()>)>,
}
#[derive(Clone, Default)]
struct Notes(Arc<Mutex<Mood>>);
impl Notes {
    fn pass_gate(&self) {
        let gate = self.0.lock().unwrap().gate.take();
        if let Some((begun, go)) = gate {
            begun.send(()).unwrap();
            go.recv().unwrap();
        }
    }
    fn hold(&self) -> (Receiver<()>, Sender<()>) {
        let ((a, begun), (go, b)) = (channel(), channel());
        self.0.lock().unwrap().gate = Some((a, b));
        (begun, go)
    }
}
fn kind(extra: Value) -> Value {
    let mut k = json!({"id": "notes", "title": {"en": "Notes", "ar": "ملاحظات"}, "description": {"en": "A notebook of your own"}, "icon": "notes", "abilities": ["read", "write"], "order": 10,
        "fields": [{"key": "token", "title": {"en": "Token"}, "kind": "secret", "required": true}, {"key": "team", "title": {"en": "Team"}, "kind": "text"}],
        "connect_op": "notes.connect", "check_op": "notes.check", "disconnect_op": "notes.disconnect", "state_op": "notes.state"});
    for (f, v) in extra.as_object().into_iter().flatten() {
        k[f] = v.clone();
    }
    k
}
impl Plugin for Notes {
    fn manifest(&self) -> Manifest {
        let id = json!({"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}});
        serde_json::from_value(json!({"id": "@test/notes", "version": "1", "namespaces": ["notes"],
            "requires": {"extension_points": ["connections.kind@^1"], "capabilities": ["secrets"]},
            "provides": [{"extension_point": "connections.kind", "operations": ["notes.connect", "notes.check", "notes.disconnect", "notes.state"], "data": kind(json!({}))}],
            "data": {"schema": {"version": 1, "collections": {"notes.kept": {"type": "object", "x-refs": "complete", "per_subject": true, "properties": {}}}}},
            "operations": {
                "notes.connect": {"kind": "outbound", "input": {"type": "object"}, "output": {"type": "object"}},
                "notes.keep": {"kind": "command", "input": {"type": "object"}, "output": {"type": "object"}},
                "notes.check": {"kind": "outbound", "input": id, "output": {"type": "object"}},
                "notes.state": {"kind": "query", "input": id, "output": {"type": "object"}},
                "notes.disconnect": {"kind": "command", "input": id, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("connections.kind", |_, _| Ok(json!({})));
        let me = self.clone();
        b.outbound("notes.connect", move |cx, i| {
            let token = i["fields"]["token"].as_str().unwrap().to_string();
            // careless on purpose: the key is kept before the service has said yes
            cx.call("notes.keep", json!({"id": i["id"], "token": token}))?;
            me.pass_gate();
            if token.starts_with("bad") {
                return Err(Error::reason(Category::Invalid, "notes.refused", &format!("The service refused {token}")).with_params(json!({"sent": token})));
            }
            Ok(match &me.0.lock().unwrap().connect {
                Value::Null => json!({"account": "ada@example.com", "expires": cx.now() + HOUR}),
                other => other.clone(),
            })
        });
        b.op("notes.keep", |tx, i| {
            tx.put("notes.kept", i["id"].as_str().unwrap(), json!({}), Expect::Any)?;
            tx.set_secret(i["id"].as_str().unwrap(), i["token"].as_str().unwrap())?;
            Ok(json!({}))
        });
        let me = self.clone();
        b.outbound("notes.check", move |cx, i| {
            if cx.secret(i["id"].as_str().unwrap())?.is_none() {
                return Err(Error::not_found("token"));
            }
            me.pass_gate();
            // a service that hands out a new key at every look
            cx.call("notes.keep", json!({"id": i["id"], "token": "a-newer-key"}))?;
            match me.0.lock().unwrap().check.clone() {
                Value::String(e) => Err(Error::reason(Category::Unsupported, "notes.away", &e)),
                Value::Null => Ok(json!({})),
                other => Ok(other),
            }
        });
        let me = self.clone();
        b.op("notes.state", move |tx, i| {
            let known = tx.get("notes.kept", i["id"].as_str().unwrap())?.is_some();
            match me.0.lock().unwrap().state.clone() {
                _ if !known => Err(Error::not_found("notebook")),
                Value::String(e) => Err(Error::internal(e)),
                Value::Null => Ok(json!({})),
                other => Ok(other),
            }
        });
        let me = self.clone();
        b.op("notes.disconnect", move |tx, i| {
            if me.0.lock().unwrap().stuck {
                return Err(Error::reason(Category::Conflict, "notes.stuck", "Not now"));
            }
            let id = i["id"].as_str().unwrap();
            tx.delete_secret(id)?;
            if !tx.delete("notes.kept", id)? {
                return Err(Error::not_found("notebook"));
            }
            Ok(json!({}))
        });
    }
}

/// Another plugin that offers a kind, as it is given.
struct Other(Value);
impl Plugin for Other {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/other", "version": "1", "namespaces": ["other"], "requires": {"extension_points": ["connections.kind@^1"]},
            "provides": [{"extension_point": "connections.kind", "operations": ["other.connect", "other.leave"], "data": self.0}],
            "operations": {"other.connect": {"kind": "outbound", "input": {"type": "object"}, "output": {"type": "object"}}, "other.leave": {"kind": "outbound", "input": {"type": "object"}, "output": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("connections.kind", |_, _| Ok(json!({})));
        b.outbound("other.connect", |_, _| Ok(json!({"account": "somebody"})));
        b.outbound("other.leave", |_, _| Ok(json!({})));
    }
}

struct Everybody;
impl Auth for Everybody {
    fn name(&self) -> &str {
        "everybody"
    }
    fn authenticate(&self, _: &dyn DbRead, c: &str, _: Millis) -> Result<Option<Identity>> {
        Ok(Some(who(c)))
    }
}
struct EverybodyPlugin;
impl Plugin for EverybodyPlugin {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/everybody", "version": "1", "fills": "auth"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Auth(Arc::new(Everybody))))
    }
}
fn who(name: &str) -> Identity {
    Identity::new(name, name, &["member"])
}

/// Every log record, down to the chattiest.
#[derive(Clone, Default)]
struct Book(Arc<Mutex<String>>);
impl LogAdapter for Book {
    fn name(&self) -> &str {
        "book"
    }
    fn min_level(&self) -> Level {
        Level::Debug
    }
    fn record(&self, r: &Record) {
        self.0.lock().unwrap().push_str(&format!("{r:?}\n"));
    }
}
struct BookPlugin(Book);
impl Plugin for BookPlugin {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/book", "version": "1", "fills": "log"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Log(Arc::new(self.0.clone()))))
    }
}

struct World {
    core: Core,
    notes: Notes,
    clock: Arc<FixedClock>,
    dir: std::path::PathBuf,
}
impl World {
    fn new() -> World {
        World::on(&["@test/notes"], None, true)
    }
    /// The same database, with these services switched on.
    fn on(kinds: &[&str], before: Option<World>, granted: bool) -> World {
        World::with(kinds, before, granted, kind(json!({"id": "other"})), Book::default())
    }
    fn with(kinds: &[&str], before: Option<World>, granted: bool, other: Value, book: Book) -> World {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let (notes, clock, dir) = match before {
            Some(w) => (w.notes.clone(), w.clock.clone(), w.dir.clone()),
            None => {
                let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let dir = std::env::temp_dir().join(format!("nuah-connections-{}-{n}", std::process::id()));
                std::fs::create_dir_all(&dir).unwrap();
                (Notes::default(), FixedClock::at(NOW), dir)
            }
        };
        let mut on = vec!["@nuah/db-sqlite", "@test/everybody", "@nuah/policy-roles", "@nuah/clock-fixed", "@nuah/ids-random", "@nuah/secrets-file", "@test/book", "@nuah/connections"];
        on.extend(kinds);
        let catalog = Catalog(vec![Arc::new(AdapterSqlite), Arc::new(EverybodyPlugin), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(SecretsFile),
            Arc::new(BookPlugin(book)), Arc::new(Connections), Arc::new(notes.clone()), Arc::new(Other(other))]);
        let mut p = Profile { name: "t".into(), enabled: on.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        p.settings.insert("@nuah/db-sqlite".into(), json!({"path": dir.join("t.db")}));
        p.settings.insert("@nuah/secrets-file".into(), json!({"key_file": dir.join("t.key")}));
        let mut grants = vec!["emit".to_string()];
        if granted && kinds.contains(&"@test/notes") {
            grants.extend(["connect", "check", "disconnect", "state"].map(|o| format!("call:@test/notes:notes.{o}")));
        }
        if granted && kinds.contains(&"@test/other") {
            grants.extend(["connect", "leave"].map(|o| format!("call:@test/other:other.{o}")));
        }
        p.grants.insert("@nuah/connections".into(), grants);
        p.grants.insert("@test/notes".into(), vec!["secrets".into()]);
        let core = Core::start(&Distribution { name: "t".into(), catalog, profile: p }).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>()));
        World { core, notes, clock, dir }
    }
    fn call(&self, w: &str, op: &str, i: Value) -> Result<Value> {
        self.clock.advance(1000);
        self.core.call_as(&who(w), op, i, None).map(|r| r.output)
    }
    fn ok(&self, w: &str, op: &str, i: Value) -> Value {
        self.call(w, op, i.clone()).unwrap_or_else(|e| panic!("{op} {i}: {e:?}"))
    }
    fn why(&self, w: &str, op: &str, i: Value) -> String {
        let e = self.call(w, op, i).unwrap_err();
        e.reason.unwrap_or_else(|| format!("{:?}", e.category))
    }
    fn connect(&self, w: &str) -> String {
        self.ok(w, "connections.connect", json!({"kind": "notes", "fields": {"token": KEY}}))["connection"]["id"].as_str().unwrap().into()
    }
    fn list(&self, w: &str) -> Vec<Value> {
        self.ok(w, "connections.list", json!({}))["connections"].as_array().unwrap().clone()
    }
    fn state(&self, w: &str, id: &str) -> String {
        self.list(w).iter().find(|c| c["id"] == id).expect("in the list")["status"].as_str().unwrap().into()
    }
    fn working(&self, w: &str) -> Value {
        self.ok(w, "connections.for", json!({"kind": "notes"}))["connection"].clone()
    }
    fn mood(&self, f: impl FnOnce(&mut Mood)) {
        f(&mut self.notes.0.lock().unwrap())
    }
    fn secrets(&self) -> u64 {
        self.core.stored_secrets().unwrap().all
    }
}
/// The rows, the secrets and the service's own records agree: none, or one of each per connection.
fn nothing_left(w: &World, people: &[&str]) {
    let rows: usize = people.iter().map(|p| w.list(p).len()).sum();
    assert_eq!((rows, w.secrets()), (0, 0));
}

#[test]
fn ada_connects_a_service_and_it_is_in_her_list() {
    let w = World::new();
    let made = w.ok("ada", "connections.connect", json!({"kind": "notes", "fields": {"token": KEY}}))["connection"].clone();
    let list = w.list("ada");
    assert_eq!(list, std::slice::from_ref(&made));
    assert_eq!((&made["kind"], &made["title"]["ar"], &made["account"], &made["status"]), (&json!("notes"), &json!("ملاحظات"), &json!("ada@example.com"), &json!("active")));
    assert_eq!(made["abilities"], json!(["read", "write"]));
    assert!(made["expires"].as_i64().unwrap() > NOW);
    assert_eq!(w.working("ada"), json!({"id": made["id"], "account": "ada@example.com", "status": "active"}));
}

#[test]
fn sam_cannot_see_check_change_or_remove_it_even_with_its_id() {
    let w = World::new();
    let id = w.connect("ada");
    let before = w.list("ada");
    let start = w.core.pulse_now().unwrap();
    assert!(w.list("sam").is_empty());
    assert_eq!(w.working("sam"), Value::Null);
    for (op, i) in [("check", json!({"id": id})), ("disconnect", json!({"id": id})), ("disconnect", json!({"id": id, "forget": true})), ("rename", json!({"id": id, "label": "Mine"}))] {
        assert_eq!(w.why("sam", &format!("connections.{op}"), i), "NotFound", "{op}");
    }
    assert_eq!(w.ok("sam", "connections.touch", json!({"id": id})), json!({"noted": false}));
    // nor may anyone write the outcome of a connect or a check by hand, for themselves or for another
    for (op, i) in [("begin", json!({"id": "x", "owner": "sam", "kind": "notes", "plugin": "@test/notes", "title": {"en": "Notes"}})), ("settle", json!({"id": id, "owner": "ada", "answer": {"account": "sam"}}))] {
        assert_eq!(w.why("sam", &format!("connections.{op}"), i), "Denied", "{op}");
    }
    assert_eq!((w.list("ada"), w.secrets()), (before, 1));
    assert!(w.core.pulse(&who("sam"), Some(&start), 50).unwrap().events.is_empty());
}

#[test]
fn the_key_is_in_no_answer_event_error_log_or_file() {
    let book = Book::default();
    let w = World::with(&["@test/notes"], None, true, Value::Null, book.clone());
    let start = w.core.pulse_now().unwrap();
    // a service that says the key back, when it takes it and when it refuses it
    w.mood(|m| m.connect = json!({"account": format!("ada with {KEY}"), "message": KEY}));
    let made = w.ok("ada", "connections.connect", json!({"kind": "notes", "fields": {"token": KEY}}));
    let refused = w.call("ada", "connections.connect", json!({"kind": "notes", "fields": {"token": format!("bad-{KEY}")}})).unwrap_err();
    assert_eq!((refused.reason.as_deref(), refused.message.as_str()), (Some("notes.refused"), "The service refused [secret]"));
    let id = made["connection"]["id"].clone();
    let checked = w.ok("ada", "connections.check", json!({"id": id}));
    let events = w.core.pulse(&who("ada"), Some(&start), 50).unwrap().events;
    assert_eq!(events.len(), 1, "{events:?}");
    w.ok("ada", "connections.disconnect", json!({"id": id}));
    let events = w.core.pulse(&who("ada"), Some(&start), 50).unwrap().events;
    for told in [made.to_string(), format!("{refused:?}"), checked.to_string(), json!(w.list("ada")).to_string(), w.ok("ada", "connections.kinds", json!({})).to_string(), format!("{events:?}")] {
        assert!(!told.contains(KEY), "{told}");
    }
    for f in std::fs::read_dir(&w.dir).unwrap().flatten() {
        assert!(!String::from_utf8_lossy(&std::fs::read(f.path()).unwrap()).contains(KEY), "{:?}", f.path());
    }
    nothing_left(&w, &["ada"]);
    std::thread::sleep(std::time::Duration::from_millis(300));
    // at the level a product runs with; the kernel's own debug line repeats what the service's plugin said, key and all
    let book = book.0.lock().unwrap();
    assert!(book.contains("core.started") && !book.contains(KEY), "{book}");
}

#[test]
fn a_connect_that_is_refused_leaves_no_line_and_no_key() {
    let w = World::new();
    let start = w.core.pulse_now().unwrap();
    assert_eq!(w.why("ada", "connections.connect", json!({"kind": "notes", "fields": {"token": "bad"}})), "notes.refused");
    assert_eq!(w.why("ada", "connections.connect", json!({"kind": "notes", "fields": {"token": "  "}})), "connections.missing_field");
    assert_eq!(w.why("ada", "connections.connect", json!({"kind": "notes", "fields": {"token": "a\nb"}})), "connections.bad_field");
    assert_eq!(w.why("ada", "connections.connect", json!({"kind": "elsewhere"})), "NotFound");
    nothing_left(&w, &["ada"]);
    assert!(w.core.pulse(&who("ada"), Some(&start), 50).unwrap().events.is_empty());
}

#[test]
fn a_key_that_cannot_be_taken_back_keeps_a_line_that_leads_to_it() {
    let w = World::new();
    w.mood(|m| m.stuck = true);
    assert_eq!(w.why("ada", "connections.connect", json!({"kind": "notes", "fields": {"token": "bad"}})), "notes.refused");
    let id = w.list("ada")[0]["id"].as_str().unwrap().to_string();
    assert_eq!((w.state("ada", &id), w.working("ada")), ("connecting".into(), Value::Null));
    w.clock.advance(HOUR);
    assert_eq!(w.state("ada", &id), "error");
    w.mood(|m| m.stuck = false);
    w.ok("ada", "connections.disconnect", json!({"id": id}));
    nothing_left(&w, &["ada"]);
}

#[test]
fn a_check_that_fails_changes_the_state_and_keeps_the_connection() {
    let w = World::new();
    let id = w.connect("ada");
    let start = w.core.pulse_now().unwrap();
    w.mood(|m| m.check = json!("The service is asleep"));
    let c = w.ok("ada", "connections.check", json!({"id": id}))["connection"].clone();
    assert_eq!((&c["status"], &c["message"], &c["account"]), (&json!("error"), &json!("The service is asleep"), &json!("ada@example.com")));
    assert_eq!((w.working("ada"), w.secrets()), (Value::Null, 1));
    // it answers again, saying nothing new
    w.mood(|m| m.check = json!({}));
    assert_eq!(w.ok("ada", "connections.check", json!({"id": id}))["connection"]["status"], "active");
    assert_eq!(w.working("ada")["id"], id);
    w.ok("ada", "connections.check", json!({"id": id}));
    let kinds: Vec<String> = w.core.pulse(&who("ada"), Some(&start), 50).unwrap().events.iter().map(|e| e.kind.clone()).collect();
    assert_eq!(kinds, ["connections.changed", "connections.changed"], "a check that changes nothing says nothing");
    // the service itself says what is wrong; what it does not mention stays
    w.mood(|m| m.check = json!({"status": "needs_key", "message": "That token has ended", "account": ""}));
    let c = w.ok("ada", "connections.check", json!({"id": id}))["connection"].clone();
    assert_eq!((&c["status"], &c["message"], &c["account"]), (&json!("needs_key"), &json!("That token has ended"), &json!("ada@example.com")));
    w.mood(|m| m.check = json!({}));
    assert_eq!(w.ok("ada", "connections.check", json!({"id": id}))["connection"]["status"], "needs_key");
    w.mood(|m| m.check = json!({"status": "on fire"}));
    assert_eq!(w.ok("ada", "connections.check", json!({"id": id}))["connection"]["status"], "error");
}

#[test]
fn a_connection_past_its_end_date_is_expired_until_a_check_brings_a_new_one() {
    let w = World::new();
    let id = w.connect("ada");
    w.clock.advance(2 * HOUR);
    assert_eq!((w.state("ada", &id), w.working("ada")), ("expired".into(), Value::Null));
    let next = w.clock.now() + 9 * HOUR;
    w.mood(|m| m.check = json!({"status": "active", "expires": next}));
    assert_eq!(w.ok("ada", "connections.check", json!({"id": id}))["connection"]["expires"], next);
    assert_eq!(w.state("ada", &id), "active");
}

#[test]
fn a_kind_that_is_off_or_not_allowed_is_unavailable_and_comes_back() {
    let w = World::new();
    let id = w.connect("ada");
    let as_it_was = w.list("ada");
    let w = World::on(&[], Some(w), true);
    let c = w.list("ada")[0].clone();
    assert_eq!((&c["status"], &c["title"]["en"], &c["account"]), (&json!("unavailable"), &json!("Notes"), &json!("ada@example.com")));
    assert_eq!(w.working("ada"), Value::Null);
    assert_eq!(w.why("ada", "connections.check", json!({"id": id})), "connections.unavailable");
    assert_eq!(w.why("ada", "connections.disconnect", json!({"id": id})), "connections.unavailable", "its key could not be removed");
    // installed, but nobody allowed the calls
    let w = World::on(&["@test/notes"], Some(w), false);
    assert_eq!(w.state("ada", &id), "unavailable");
    let k = w.ok("ada", "connections.kinds", json!({}))["kinds"][0].clone();
    assert_eq!((&k["available"], &k["problem"]), (&json!(false), &json!("not_allowed")));
    assert_eq!(w.why("ada", "connections.connect", json!({"kind": "notes", "fields": {"token": KEY}})), "connections.unavailable");
    let w = World::on(&["@test/notes"], Some(w), true);
    assert_eq!(w.list("ada"), as_it_was);
    assert_eq!(w.working("ada")["id"], id);
    w.ok("ada", "connections.disconnect", json!({"id": id}));
    nothing_left(&w, &["ada"]);
}

#[test]
fn a_line_whose_plugin_is_gone_for_good_can_be_forgotten_and_says_the_key_stayed() {
    let w = World::new();
    let id = w.connect("ada");
    let w = World::on(&[], Some(w), true);
    assert_eq!(w.ok("ada", "connections.disconnect", json!({"id": id, "forget": true})), json!({"removed": true, "key_left": true}));
    assert!(w.list("ada").is_empty());
}

#[test]
fn a_removal_that_fails_removes_nothing() {
    let w = World::new();
    let id = w.connect("ada");
    w.mood(|m| m.stuck = true);
    assert_eq!(w.why("ada", "connections.disconnect", json!({"id": id})), "connections.not_removed");
    assert_eq!((w.state("ada", &id), w.secrets()), ("active".into(), 1));
}

#[test]
fn two_connects_at_once_make_two_whole_connections() {
    let w = World::new();
    let (begun, go) = w.notes.hold();
    std::thread::scope(|s| {
        let slow = s.spawn(|| w.connect("ada"));
        begun.recv().unwrap();
        assert_eq!(w.list("ada")[0]["status"], "connecting");
        assert_eq!(w.working("ada"), Value::Null, "one that is not finished is not used");
        let id = w.list("ada")[0]["id"].clone();
        assert_eq!(w.why("ada", "connections.check", json!({"id": id})), "connections.busy");
        let quick = w.connect("ada");
        assert_eq!(w.working("ada")["id"], quick);
        go.send(()).unwrap();
        assert_ne!(slow.join().unwrap(), quick);
    });
    let states: Vec<Value> = w.list("ada").iter().map(|c| c["status"].clone()).collect();
    assert_eq!((states, w.secrets()), (vec![json!("active"), json!("active")], 2));
}

#[test]
fn a_disconnect_while_a_check_or_a_connect_runs_leaves_nothing_behind() {
    let w = World::new();
    let id = w.connect("ada");
    let (begun, go) = w.notes.hold();
    std::thread::scope(|s| {
        let check = s.spawn(|| w.why("ada", "connections.check", json!({"id": id})));
        begun.recv().unwrap();
        w.ok("ada", "connections.disconnect", json!({"id": id}));
        go.send(()).unwrap();
        assert_eq!(check.join().unwrap(), "NotFound");
    });
    nothing_left(&w, &["ada"]);
    let (begun, go) = w.notes.hold();
    std::thread::scope(|s| {
        let connect = s.spawn(|| w.why("ada", "connections.connect", json!({"kind": "notes", "fields": {"token": KEY}})));
        begun.recv().unwrap();
        let id = w.list("ada")[0]["id"].clone();
        w.ok("ada", "connections.disconnect", json!({"id": id}));
        go.send(()).unwrap();
        assert_eq!(connect.join().unwrap(), "NotFound");
    });
    nothing_left(&w, &["ada"]);
}

#[test]
fn a_connection_never_moves_to_another_plugin_with_the_same_kind() {
    let same = |w| World::with(&["@test/other"], Some(w), true, json!({"id": "notes", "title": {"en": "Other notes"}, "abilities": [], "fields": [], "connect_op": "other.connect"}), Book::default());
    let w = World::new();
    let id = w.connect("ada");
    let w = same(w);
    assert_eq!((w.state("ada", &id), w.list("ada")[0]["title"]["en"].clone()), ("unavailable".into(), json!("Notes")));
    assert_eq!(w.working("ada"), Value::Null);
    // with both on, the old one works and a new one cannot say which is meant
    let w = World::with(&["@test/notes", "@test/other"], Some(w), true, json!({"id": "notes", "title": {"en": "Other notes"}, "abilities": [], "fields": [], "connect_op": "other.connect"}), Book::default());
    assert_eq!(w.state("ada", &id), "active");
    assert_eq!(w.ok("ada", "connections.kinds", json!({}))["kinds"][0]["problem"], "offered_twice");
    assert_eq!(w.why("ada", "connections.connect", json!({"kind": "notes", "fields": {"token": KEY}})), "connections.unavailable");
}

#[test]
fn a_kind_may_name_only_its_own_operations_and_must_be_able_to_forget_a_key() {
    let secret = json!([{"key": "k", "title": {"en": "Key"}, "kind": "secret"}]);
    for (data, problem) in [
        (json!({"id": "other", "title": {"en": "Other"}, "abilities": [], "fields": secret, "connect_op": "notes.connect", "disconnect_op": "notes.disconnect"}), json!("not_allowed")),
        (json!({"id": "other", "title": {"en": "Other"}, "abilities": [], "fields": secret, "connect_op": "other.connect"}), json!("no_removal")),
        (json!({"id": "other", "title": {"en": "Other"}, "abilities": [], "fields": [], "connect_op": "other.connect", "disconnect_op": "other.leave"}), json!("no_removal")),
        (json!({"id": "other", "title": {"en": "Other"}, "abilities": [], "fields": [], "connect_op": "other.connect"}), Value::Null),
    ] {
        let w = World::with(&["@test/notes", "@test/other"], None, true, data, Book::default());
        let kinds = w.ok("ada", "connections.kinds", json!({}))["kinds"].clone();
        assert_eq!(kinds[1]["problem"], problem, "{kinds}");
        let got = w.call("ada", "connections.connect", json!({"kind": "other", "fields": {"k": "v"}}));
        assert_eq!(got.is_ok(), problem.is_null());
    }
}

#[test]
fn a_connection_is_named_noted_and_told_of_without_its_account() {
    let w = World::new();
    let start = w.core.pulse_now().unwrap();
    let id = w.ok("ada", "connections.connect", json!({"kind": "notes", "fields": {"token": KEY}, "label": " Work "}))["connection"]["id"].clone();
    assert_eq!(w.list("ada")[0]["label"], "Work");
    assert_eq!(w.ok("ada", "connections.rename", json!({"id": id, "label": "Home"}))["connection"]["label"], "Home");
    assert_eq!(w.ok("ada", "connections.touch", json!({"id": id})), json!({"noted": true}));
    assert!(w.list("ada")[0]["last_used"].as_i64().unwrap() > NOW);
    w.ok("ada", "connections.disconnect", json!({"id": id}));
    let events = w.core.pulse(&who("ada"), Some(&start), 50).unwrap().events;
    let told: Vec<(&str, &Value)> = events.iter().map(|e| (e.kind.as_str(), &e.data)).collect();
    let data = json!({"on": {"type": "connections.connection", "id": id}, "kind": "notes", "status": "active"});
    assert_eq!(told, [("connections.connected", &data), ("connections.changed", &data), ("connections.disconnected", &data)]);
}

#[test]
fn with_no_service_installed_the_list_is_empty_and_works() {
    let w = World::on(&[], None, true);
    assert_eq!(w.ok("ada", "connections.kinds", json!({})), json!({"kinds": []}));
    assert!(w.list("ada").is_empty());
    assert_eq!(w.working("ada"), Value::Null);
    assert_eq!(w.why("ada", "connections.connect", json!({"kind": "notes"})), "NotFound");
}

#[test]
fn a_person_has_a_hundred_connections_at_most() {
    let w = World::with(&["@test/other"], None, true, json!({"id": "other", "title": {"en": "Other"}, "abilities": [], "fields": [], "connect_op": "other.connect"}), Book::default());
    for _ in 0..100 {
        w.ok("ada", "connections.connect", json!({"kind": "other"}));
    }
    assert_eq!(w.why("ada", "connections.connect", json!({"kind": "other"})), "connections.too_many");
    assert_eq!(w.list("ada").len(), 100);
    w.ok("sam", "connections.connect", json!({"kind": "other"}));
}

#[test]
fn the_list_follows_what_the_kind_knows_without_a_check() {
    let w = World::new();
    let id = w.connect("ada");
    let now = |s: Value| {
        w.mood(|m| m.state = s);
        let c = w.list("ada")[0].clone();
        assert_eq!(w.ok("ada", "connections.get", json!({"id": id}))["connection"]["status"], c["status"]);
        assert_eq!(w.working("ada").is_object(), c["status"] == "active");
        (c["status"].as_str().unwrap().to_string(), c["message"].clone())
    };
    let is = |s: &str, m: Value| (s.to_string(), m);
    assert_eq!(now(json!({"status": "needs_key", "message": "Refused"})), is("needs_key", json!("Refused")));
    assert_eq!(now(json!({"status": "paused"})), is("paused", Value::Null));
    assert_eq!(now(json!({"status": "wonderful"})).0, "error", "a word nobody knows is no good news");
    // it knows nothing, or fails: what was written down counts
    for s in [Value::Null, json!("broken"), json!({"message": "only words"})] {
        assert_eq!(now(s), is("active", Value::Null));
    }
    // a check that did not finish stays told, unless the kind knows something worse
    w.mood(|m| m.check = json!("Away"));
    w.ok("ada", "connections.check", json!({"id": id}));
    assert_eq!(now(json!({"status": "active"})), is("error", json!("Away")));
    assert_eq!(now(json!({"status": "needs_key"})).0, "needs_key");
    w.mood(|m| m.check = json!({"status": "needs_chat"}));
    w.ok("ada", "connections.check", json!({"id": id}));
    assert_eq!(now(json!({"status": "active"})).0, "active", "the chat came after the check");
    // removed on its own side
    w.ok("ada", "notes.disconnect", json!({"id": id}));
    assert_eq!(now(json!({"status": "active"})).0, "error");
    assert_eq!(w.ok("ada", "connections.disconnect", json!({"id": id})), json!({"removed": true, "key_left": false}));
}

#[test]
fn a_kind_whose_state_may_not_be_asked_works_as_before() {
    for op in [json!("other.connect"), json!("other.nothing"), json!("notes.state")] {
        let data = json!({"id": "other", "title": {"en": "Other"}, "abilities": [], "fields": [], "connect_op": "other.connect", "state_op": op});
        let w = World::with(&["@test/notes", "@test/other"], None, true, data, Book::default());
        w.mood(|m| m.state = json!({"status": "needs_key"}));
        let c = w.ok("ada", "connections.connect", json!({"kind": "other"}))["connection"].clone();
        assert_eq!((&c["status"], &c["account"]), (&json!("active"), &json!("somebody")), "{op}");
    }
}
