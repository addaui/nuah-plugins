// SPDX-License-Identifier: Apache-2.0
//! Ada connects a place that keeps her lambdas and calls them from here. A yes is for what a lambda reached when she gave it, nothing is
//! called twice, and nobody else calls anything with her key. The place is made up, and answers in the words of `@nuah/lambdas` and
//! `@nuah/code-runs`.
use nuah_actions::Actions;
use nuah_adapters::*;
use nuah_connections::Connections;
use nuah_kernel::*;
use nuah_remote_lambdas::RemoteLambdas;
use nuah_triggers::Triggers;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PLACE: &str = "https://lambdas.example.com";
/// Made up for these tests.
const KEY: &str = "pretend-key-of-ada";

/// The place: its lambdas, what a run comes to, how often it is still at work before that, and all it was asked.
struct Place {
    lambdas: Vec<Value>,
    /// Other versions of them, asked for by number.
    older: Vec<Value>,
    ends: Value,
    busy: usize,
    closed: bool,
    /// The operations that get no answer. The place does what they ask all the same.
    broken: Vec<&'static str>,
    /// Says this instead, with this status.
    says: Vec<(&'static str, u16, String)>,
    /// A better version comes in right after a lambda was looked at.
    hurries: bool,
    asked: Vec<(NetRequest, Value)>,
}
#[derive(Clone)]
struct World(Arc<Mutex<Place>>);
fn weather() -> Value {
    json!({"id": "l1", "name": "weather-now", "about": "The weather of a city now", "runtime": "python", "version": 2, "state": "works", "reach": ["api.weather.example"], "newest": 2, "used": 2, "changed": 10,
        "shape": {"type": "object", "properties": {"city": {"type": "string"}}, "required": ["city"]}, "example": {"city": "Riyadh"}, "secrets": [{"name": "weather", "address": "api.weather.example", "env": "WEATHER_KEY"}],
        "code": "def main(input): ...", "versions": []})
}
fn sum() -> Value {
    json!({"id": "l2", "name": "sum", "runtime": "node", "version": 1, "state": "works", "reach": [], "newest": 1, "used": 1, "changed": 11, "code": "export default (i) => i", "versions": []})
}
impl World {
    fn answer(&self, op: &str, i: &Value) -> std::result::Result<Value, Value> {
        let mut p = self.0.lock().unwrap();
        let none = || json!({"category": "not_found", "reason": "lambdas.none", "message": "There is no such lambda"});
        Ok(match op {
            "lambdas.list" => json!({"lambdas": p.lambdas.iter().map(|l| {
                let mut l = l.clone();
                let o = l.as_object_mut().unwrap();
                for k in ["code", "shape", "example", "versions"] {
                    o.remove(k);
                }
                if let Some(s) = o.get("secrets").and_then(|s| s.as_array()).cloned() {
                    o.insert("secrets".into(), s.iter().map(|s| s["name"].clone()).collect());
                }
                l
            }).collect::<Vec<_>>()}),
            "lambdas.get" => {
                let at = p.lambdas.iter().position(|l| l["name"] == i["name"]).ok_or_else(none)?;
                let mut l = p.lambdas[at].clone();
                if let Some(v) = i["version"].as_i64().filter(|v| l["version"] != *v) {
                    l = p.older.iter().find(|o| o["name"] == i["name"] && o["version"] == v).cloned().ok_or_else(|| json!({"category": "not_found", "reason": "lambdas.no_version", "message": "There is no such version"}))?;
                }
                if p.hurries {
                    p.lambdas[at]["version"] = json!(l["version"].as_i64().unwrap() + 1);
                    p.lambdas[at]["reach"] = json!(["elsewhere.example"]);
                }
                l
            }
            "lambdas.call" => {
                let l = p.lambdas.iter().find(|l| l["name"] == i["name"]).ok_or_else(none)?;
                if l["state"] == "not_tried" && l["secrets"].is_array() {
                    return Err(json!({"category": "denied", "reason": "lambdas.owner_first", "message": "Its owner tries it first"}));
                }
                json!({"run": "run-1", "version": i["version"], "first": false})
            }
            "code_runs.start" => json!({"run": "run-7"}),
            "lambdas.save" => {
                let there = p.lambdas.iter().find(|l| l["name"] == i["name"]);
                if i["new"] == true && there.is_some() {
                    return Err(json!({"category": "conflict", "reason": "lambdas.exists", "message": "There is one already"}));
                }
                if i["after"].is_i64() && there.is_none_or(|l| l["newest"] != i["after"]) {
                    return Err(json!({"category": "conflict", "reason": "lambdas.newer", "message": "Version 3 is newer"}));
                }
                json!({"id": "l1", "version": i["after"].as_i64().unwrap_or(0) + 1, "run": "run-8"})
            }
            "code_runs.stop" => json!({}),
            "code_runs.file" if i["name"] == "chart.png" && i["index"].as_u64().unwrap_or(0) < 2 => json!({"name": "chart.png", "type": "image/png", "size": 5, "pieces": 2, "data": if i["index"] == 1 { "ZGU=" } else { "YWJj" }, "more": "unasked"}),
            "code_runs.file" => return Err(json!({"category": "not_found", "message": "There is no such file"})),
            "code_runs.look" if p.busy > 0 => {
                p.busy -= 1;
                json!({"run": "run-1", "state": "working", "log": "", "next": 0, "cut": false})
            }
            "code_runs.look" => {
                let mut end = json!({"run": "run-1", "state": "done", "log": "", "next": 0, "cut": false, "ms": 230});
                for (k, v) in p.ends.as_object().unwrap() {
                    end[k] = v.clone();
                }
                let log = end["log"].as_str().unwrap().to_string();
                end["log"] = json!(log[(i["from"].as_u64().unwrap_or(0) as usize).min(log.len())..]);
                end
            }
            other => return Err(json!({"category": "not_found", "message": format!("no operation {other}")})),
        })
    }
}
impl Net for World {
    fn name(&self) -> &str {
        "@test/world"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        let input: Value = serde_json::from_slice(r.body.as_deref().unwrap_or(b"null")).unwrap();
        let op = r.url.strip_prefix(&format!("{PLACE}/link/call/")).unwrap_or_else(|| panic!("nobody lives at {}", r.url)).to_string();
        let (broken, closed, says) = {
            let mut p = self.0.lock().unwrap();
            p.asked.push((r.clone(), input.clone()));
            (p.broken.contains(&op.as_str()), p.closed, p.says.iter().find(|s| s.0 == op).cloned())
        };
        let key = r.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case("authorization")).map(|(_, v)| v.as_str());
        let (status, body) = match says {
            Some((_, s, b)) => (s, b),
            None if closed || key != Some(&format!("Bearer {KEY}")) => (401, json!({"ok": false, "error": {"category": "unauthenticated", "message": format!("I do not know {key:?}")}}).to_string()),
            None => match self.answer(&op, &input) {
                Ok(out) => (200, json!({"ok": true, "output": out}).to_string()),
                Err(e) => (404, json!({"ok": false, "error": e}).to_string()),
            },
        };
        if broken {
            return Err(Error::internal(format!("the line to {} broke", r.url)));
        }
        Ok(NetResponse { status, url: r.url.clone(), headers: vec![], body: body.into_bytes(), truncated: false })
    }
}
impl Plugin for World {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/world", "version": "1", "fills": "net"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Net(Arc::new(self.clone()))))
    }
}
/// Hears what a rule sends on.
#[derive(Clone, Default)]
struct Bell(Arc<Mutex<Vec<String>>>);
impl Plugin for Bell {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/bell", "version": "1", "namespaces": ["bell"], "requires": {"extension_points": ["actions.action@^1"]}, "permissions": {"bell.use": {"default": ["member"]}},
            "provides": [{"extension_point": "actions.action", "operations": ["bell.ring"], "data": {"actions": [{"id": "bell.ring", "operation": "bell.ring", "title": "Ring", "fields": [{"name": "text", "title": "Words", "type": "text"}]}]}}],
            "operations": {"bell.ring": {"kind": "command", "permission": "bell.use", "input": {"type": "object"}}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("actions.action", |_, _| Ok(json!({})));
        let heard = self.0.clone();
        b.op("bell.ring", move |tx, i| {
            heard.lock().unwrap().push(format!("{}: {}", tx.who().subject, i["text"].as_str().unwrap_or("")));
            Ok(json!({}))
        });
    }
}

/// Everybody has an account.
struct Everybody;
impl Auth for Everybody {
    fn name(&self) -> &str {
        "everybody"
    }
    fn authenticate(&self, _: &dyn DbRead, c: &str, _: Millis) -> Result<Option<Identity>> {
        Ok(Some(Identity::new(c, c, &["member"])))
    }
    fn person(&self, _: &dyn DbRead, s: &str) -> Result<Option<Identity>> {
        Ok(Some(Identity::new(s, s, &["member"])))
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

struct Rig(Core, World, Bell);
impl Rig {
    fn new() -> Rig {
        static N: AtomicUsize = AtomicUsize::new(0);
        let place = Place { lambdas: vec![weather(), sum()], older: vec![], ends: json!({"log": "asked\n", "answer": {"warm": 31}}), busy: 0, closed: false, broken: vec![], says: vec![], hurries: false, asked: vec![] };
        let (world, bell) = (World(Arc::new(Mutex::new(place))), Bell::default());
        let all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(EverybodyPlugin), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(SecretsFile), Arc::new(world.clone()), Arc::new(Connections), Arc::new(Actions), Arc::new(Triggers), Arc::new(bell.clone()), Arc::new(RemoteLambdas)];
        let mut p = Profile { name: "t".into(), enabled: all.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
        let key = std::env::temp_dir().join(format!("nuah-remote-lambdas-{}-{}.key", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        p.settings.insert("@nuah/secrets-file".into(), json!({"key_file": key}));
        let mut grant = |id: &str, all: &[&str]| p.grants.insert(id.into(), all.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        grant("@nuah/remote-lambdas", &["net", "secrets", "emit", "call:@nuah/connections:connections.touch", "call:@nuah/connections:connections.check"]);
        grant("@nuah/connections", &["emit", "call:@nuah/remote-lambdas:remote_lambdas.connect", "call:@nuah/remote-lambdas:remote_lambdas.check", "call:@nuah/remote-lambdas:remote_lambdas.disconnect"]);
        grant("@nuah/actions", &["call:@nuah/remote-lambdas:remote_lambdas.do", "call:@test/bell:bell.ring"]);
        grant("@nuah/triggers", &["serve", "delegate", "call:@nuah/actions:actions.check", "call:@nuah/actions:actions.run", "call:@nuah/actions:actions.note", "event:@nuah/remote-lambdas:remote_lambdas.answered", "event:@nuah/remote-lambdas:remote_lambdas.failed"]);
        let core = Core::start(&Distribution { name: "t".into(), catalog: Catalog(all), profile: p }).unwrap_or_else(|p| panic!("{p:#?}"));
        Rig(core, world, bell)
    }
    fn place<T>(&self, f: impl FnOnce(&mut Place) -> T) -> T {
        f(&mut self.1 .0.lock().unwrap())
    }
    fn call(&self, who: &str, op: &str, i: Value) -> Result<Value> {
        self.0.call_as(&Identity::new(who, who, &["member"]), op, i, None).map(|r| r.output)
    }
    fn connect(&self, address: &str, key: &str) -> Result<Value> {
        self.call("ada", "connections.connect", json!({"kind": "lambdas", "fields": {"address": address, "key": key}})).map(|o| o["connection"].clone())
    }
    fn connected() -> Rig {
        let r = Rig::new();
        r.connect(PLACE, KEY).unwrap();
        r
    }
    fn known(&self) -> Vec<Value> {
        self.call("ada", "remote_lambdas.list", json!({})).unwrap()["lambdas"].as_array().unwrap().clone()
    }
    fn id(&self, name: &str) -> Value {
        self.known().iter().find(|l| l["name"] == name).unwrap_or_else(|| panic!("{name} is listed"))["id"].clone()
    }
    fn weather(&self) -> Result<Value> {
        self.call("ada", "remote_lambdas.call", json!({"lambda": self.id("weather-now"), "input": {"city": "Riyadh"}}))
    }
    fn act(&self, id: &Value, json: &str) -> Value {
        self.call("ada", "actions.run", json!({"action": "remote_lambdas.do", "input": {"lambda": id, "json": json}})).unwrap()
    }
    fn asked(&self, op: &str) -> Vec<Value> {
        self.place(|p| p.asked.iter().filter(|(r, _)| r.url.ends_with(&format!("/link/call/{op}"))).map(|(_, i)| i.clone()).collect())
    }
    fn change(&self, f: impl FnOnce(&mut Value)) {
        self.place(|p| {
            f(&mut p.lambdas[0]);
            p.lambdas[0]["changed"] = json!(p.lambdas[0]["changed"].as_i64().unwrap() + 1);
        })
    }
}
fn why(e: Error) -> String {
    e.reason.unwrap_or_default()
}

#[test]
fn a_connected_place_shows_its_lambdas_and_one_is_called() {
    let r = Rig::connected();
    let all = r.known();
    assert_eq!(all.len(), 2);
    let w = all.iter().find(|l| l["name"] == "weather-now").unwrap();
    assert_eq!((&w["reach"], &w["secrets"], &w["shape"]["required"]), (&json!(["api.weather.example"]), &json!(["weather"]), &json!(["city"])));
    assert!(w.get("code").is_none(), "the code stays there");
    // whoever picks one in a schedule or a rule says yes to this
    assert_eq!(w["title"], "weather-now: calls api.weather.example, uses your secret weather");
    assert_eq!(all.iter().find(|l| l["name"] == "sum").unwrap()["title"], "sum: calls no address");
    let got = r.weather().unwrap();
    assert_eq!((&got["state"], &got["answer"], &got["version"], &got["ms"]), (&json!("done"), &json!({"warm": 31}), &json!(2), &json!(230)));
    // exactly the version that was looked at, with the input as it is
    assert_eq!(r.asked("lambdas.call"), [json!({"name": "weather-now", "version": 2, "input": {"city": "Riyadh"}})]);
}

#[test]
fn the_newest_code_of_one_is_read_with_all_that_belongs_to_it() {
    let r = Rig::connected();
    let at = r.known()[0]["connection"].clone();
    let read = |more: Value| {
        let mut i = json!({"connection": at, "name": "weather-now"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        r.call("ada", "remote_lambdas.code", i)
    };
    let c = read(json!({})).unwrap();
    assert_eq!((&c["code"], &c["runtime"], &c["version"], &c["used"], &c["place"]), (&json!("def main(input): ..."), &json!("python"), &json!(2), &json!(2), &json!("lambdas.example.com")));
    assert_eq!((&c["reach"], &c["secrets"], &c["example"]), (&json!(["api.weather.example"]), &json!(["weather"]), &json!({"city": "Riyadh"})));
    // a newer one that has not worked yet is the one a change is made from
    r.place(|p| {
        p.lambdas[0]["newer"] = json!({"version": 3, "state": "not_tried"});
        let mut newer = p.lambdas[0].clone();
        (newer["version"], newer["code"], newer["state"]) = (json!(3), json!("def main(input): return 3"), json!("not_tried"));
        p.older.push(newer);
    });
    let c = read(json!({})).unwrap();
    assert_eq!((&c["version"], &c["code"], &c["state"], &c["used"]), (&json!(3), &json!("def main(input): return 3"), &json!("not_tried"), &json!(2)));
    assert_eq!(read(json!({"version": 2})).unwrap()["code"], "def main(input): ...");
    assert_eq!(why(read(json!({"version": 9})).unwrap_err()), "remote_lambdas.no_version");
    // nobody knows yet whether that one stays
    r.place(|p| p.lambdas[0]["newer"]["state"] = json!("checking"));
    assert_eq!(why(read(json!({})).unwrap_err()), "remote_lambdas.checking");
    assert_eq!(why(r.call("ada", "remote_lambdas.code", json!({"connection": at, "name": "other"})).unwrap_err()), "remote_lambdas.gone");
    assert_eq!(why(r.call("bob", "remote_lambdas.code", json!({"connection": at, "name": "sum"})).unwrap_err()), "remote_lambdas.not_connected");
}

#[test]
fn code_is_tried_with_its_way_out_closed() {
    let r = Rig::connected();
    let at = r.known()[0]["connection"].clone();
    let i = json!({"connection": at, "runtime": "python", "code": "def main(i): return i", "packages": ["greet"], "input": null});
    let got = r.call("ada", "remote_lambdas.try", i.clone()).unwrap();
    assert_eq!((&got["state"], &got["answer"], &got["run"], &got["connection"]), (&json!("done"), &json!({"warm": 31}), &json!("run-7"), &at));
    assert_eq!(r.asked("code_runs.start"), [json!({"runtime": "python", "code": "def main(i): return i", "packages": ["greet"], "input": null, "reach": []})]);
    // whoever tries cannot open it
    let mut open = i.clone();
    open["reach"] = json!(["api.weather.example"]);
    assert_eq!(r.call("ada", "remote_lambdas.try", open).unwrap_err().category, Category::Invalid);
    // a line that breaks may have begun it: it is not sent again
    r.place(|p| p.broken = vec!["code_runs.start"]);
    assert_eq!(r.call("ada", "remote_lambdas.try", i.clone()).unwrap()["state"], "unknown");
    assert_eq!(r.asked("code_runs.start").len(), 2);
    assert_eq!(why(r.call("bob", "remote_lambdas.try", i).unwrap_err()), "remote_lambdas.not_connected");
}

#[test]
fn files_go_along_with_code_and_what_it_made_is_fetched_in_pieces() {
    let r = Rig::connected();
    let id = r.known()[0]["connection"].clone();
    let files = json!([{"name": "sales of مايو.csv", "data": "YSxi"}]);
    r.call("ada", "remote_lambdas.try", json!({"connection": id, "runtime": "python", "code": "x", "files": files, "limits": {"ms": 120_000}})).unwrap();
    let sent = r.asked("code_runs.start").pop().unwrap();
    assert_eq!((&sent["files"], &sent["limits"], &sent["reach"]), (&files, &json!({"ms": 120_000}), &json!([])));
    let piece = |who: &str, name: &str, index: u64| r.call(who, "remote_lambdas.file", json!({"connection": id, "run": "run-7", "name": name, "index": index}));
    assert_eq!(piece("ada", "chart.png", 0).unwrap(), json!({"name": "chart.png", "type": "image/png", "size": 5, "pieces": 2, "data": "YWJj"}));
    assert_eq!(piece("ada", "chart.png", 1).unwrap()["data"], "ZGU=");
    // without a number it is the first
    assert_eq!(r.call("ada", "remote_lambdas.file", json!({"connection": id, "run": "run-7", "name": "chart.png"})).unwrap()["data"], "YWJj");
    assert_eq!(r.asked("code_runs.file").last().unwrap()["index"], 0);
    assert!(piece("ada", "other.png", 0).is_err());
    let asked = r.asked("code_runs.file").len();
    assert_eq!(why(piece("ben", "chart.png", 0).unwrap_err()), "remote_lambdas.not_connected");
    assert_eq!(r.asked("code_runs.file").len(), asked);
}

#[test]
fn files_too_big_for_one_call_are_refused_before_anything_is_sent() {
    let r = Rig::connected();
    let go = |data: String| r.call("ada", "remote_lambdas.try", json!({"connection": r.known()[0]["connection"].clone(), "runtime": "python", "code": "x", "files": [{"name": "a", "data": data}]}));
    assert_eq!(why(go("A".repeat(7 << 20)).unwrap_err()), "remote_lambdas.too_big");
    assert!(r.asked("code_runs.start").is_empty());
    // a file of 4 MB fits
    go("A".repeat((4 << 20) / 3 * 4)).unwrap();
    // something on the way takes less: it did not arrive, which is known
    r.place(|p| p.says = vec![("code_runs.start", 413, "<html>too large</html>".into())]);
    assert_eq!(why(go("AAAA".into()).unwrap_err()), "remote_lambdas.too_big");
}

#[test]
fn a_change_is_kept_only_after_the_version_it_was_made_from() {
    let r = Rig::connected();
    let at = r.known()[0]["connection"].clone();
    let save = |more: Value| {
        let mut i = json!({"connection": at, "name": "weather-now", "runtime": "python", "code": "def main(input): return 2"});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        r.call("ada", "remote_lambdas.save", i)
    };
    // without a word of an earlier one it is a new one, and never takes the place of another
    assert_eq!(why(save(json!({})).unwrap_err()), "remote_lambdas.exists");
    let got = save(json!({"name": "fresh", "about": "New", "reach": ["a.example"]})).unwrap();
    assert_eq!((&got["version"], &got["run"], &got["state"], &got["place"]), (&json!(1), &json!("run-8"), &json!("done"), &json!("lambdas.example.com")));
    assert_eq!(r.asked("lambdas.save")[1], json!({"name": "fresh", "runtime": "python", "code": "def main(input): return 2", "about": "New", "reach": ["a.example"], "new": true}));
    // what a change does not name stays as it was in that version
    r.place(|p| (p.lambdas[0]["packages"], p.lambdas[0]["limits"]) = (json!(["greet"]), json!({"ms": 5000})));
    assert_eq!(save(json!({"after": 2})).unwrap()["version"], 3);
    let sent = r.asked("lambdas.save").pop().unwrap();
    assert_eq!((&sent["after"], &sent["packages"], &sent["reach"], &sent["secrets"], &sent["limits"]), (&json!(2), &json!(["greet"]), &json!(["api.weather.example"]), &json!(["weather"]), &json!({"ms": 5000})));
    assert_eq!((&sent["example"], &sent["shape"]["required"], sent.get("new")), (&json!({"city": "Riyadh"}), &json!(["city"]), None));
    // what it names is taken; the shape of the old example says nothing of a new one, and packages belong to their language
    save(json!({"after": 2, "example": {"town": "Riyadh"}, "secrets": [], "runtime": "node"})).unwrap();
    let sent = r.asked("lambdas.save").pop().unwrap();
    assert_eq!((&sent["example"], sent.get("shape"), &sent["secrets"], sent.get("packages")), (&json!({"town": "Riyadh"}), None, &json!([]), None));
    // somebody was faster
    r.place(|p| p.lambdas[0]["newest"] = json!(3));
    assert_eq!(why(save(json!({"after": 2})).unwrap_err()), "remote_lambdas.newer");
}

#[test]
fn a_line_that_breaks_while_it_is_kept_is_unknown_and_nothing_is_sent_twice() {
    let r = Rig::connected();
    let at = r.known()[0]["connection"].clone();
    r.place(|p| p.broken = vec!["lambdas.save"]);
    let got = r.call("ada", "remote_lambdas.save", json!({"connection": at, "name": "fresh", "runtime": "python", "code": "x"})).unwrap();
    assert_eq!((&got["state"], got.get("version")), (&json!("unknown"), None));
    assert!(got["why"].as_str().unwrap().contains("lambdas.example.com"), "{got}");
    assert_eq!(r.asked("lambdas.save").len(), 1);
    assert_eq!(why(r.call("bob", "remote_lambdas.save", json!({"connection": at, "name": "fresh", "runtime": "python", "code": "x"})).unwrap_err()), "remote_lambdas.not_connected");
}

#[test]
fn a_better_version_with_the_same_reach_goes_on() {
    let r = Rig::connected();
    let id = r.id("weather-now");
    r.change(|l| (l["version"], l["about"]) = (json!(3), json!("Better words")));
    assert_eq!(r.call("ada", "remote_lambdas.call", json!({"lambda": id, "input": {"city": "Riyadh"}})).unwrap()["version"], 3);
    r.call("ada", "remote_lambdas.refresh", json!({})).unwrap();
    assert_eq!((r.id("weather-now"), r.known().len()), (id, 2));
    assert!(r.known().iter().any(|l| l["about"] == "Better words"));
}

#[test]
fn one_that_wants_more_is_not_called_until_there_is_a_new_yes() {
    for more in ["reach", "secrets"] {
        let r = Rig::connected();
        let id = r.id("weather-now");
        r.change(|l| match more {
            "reach" => l["reach"] = json!(["api.weather.example", "elsewhere.example"]),
            _ => l["secrets"] = json!([{"name": "weather", "address": "api.weather.example", "env": "WEATHER_KEY"}, {"name": "extra", "address": "api.weather.example", "env": "EXTRA_KEY"}]),
        });
        let e = r.call("ada", "remote_lambdas.call", json!({"lambda": id})).unwrap_err();
        assert!(e.message.contains(if more == "reach" { "elsewhere.example" } else { "extra" }), "{}", e.message);
        assert_eq!(why(e), "remote_lambdas.wants_more");
        assert!(r.asked("lambdas.call").is_empty());
        // the list knows it now, as another thing to say yes to
        let new = r.id("weather-now");
        assert_ne!(new, id);
        r.call("ada", "remote_lambdas.call", json!({"lambda": new})).unwrap();
        // and the old yes is worth nothing still
        assert_eq!(why(r.call("ada", "remote_lambdas.call", json!({"lambda": id})).unwrap_err()), "remote_lambdas.wants_more");
    }
}

#[test]
fn one_that_reaches_less_goes_on() {
    let r = Rig::connected();
    let id = r.id("weather-now");
    r.change(|l| (l["reach"], l["secrets"]) = (json!([]), Value::Null));
    r.call("ada", "remote_lambdas.refresh", json!({})).unwrap();
    assert_eq!(r.call("ada", "remote_lambdas.call", json!({"lambda": id})).unwrap()["state"], "done");
}

#[test]
fn a_version_that_comes_in_between_is_not_the_one_that_is_called() {
    let r = Rig::connected();
    r.place(|p| p.hurries = true);
    r.weather().unwrap();
    assert_eq!(r.asked("lambdas.call")[0]["version"], 2);
}

#[test]
fn a_line_that_breaks_is_unknown_and_nothing_is_called_twice() {
    let r = Rig::connected();
    r.place(|p| p.broken = vec!["lambdas.call"]);
    let got = r.weather().unwrap();
    assert_eq!((&got["state"], got.get("run")), (&json!("unknown"), None));
    assert_eq!(r.asked("lambdas.call").len(), 1);
    // a proxy that speaks for the place does not know either, nor does a place that failed inside
    for (status, says) in [(502, "<html>Bad gateway</html>".to_string()), (500, json!({"ok": false, "error": {"category": "internal", "message": "it broke"}}).to_string())] {
        let r = Rig::connected();
        r.place(|p| p.says = vec![("lambdas.call", status, says)]);
        assert_eq!(r.weather().unwrap()["state"], "unknown");
    }
    // when only the looking fails, the run is still named and can be looked at again
    let r = Rig::connected();
    r.place(|p| p.broken = vec!["code_runs.look"]);
    let got = r.weather().unwrap();
    assert_eq!((&got["state"], &got["run"]), (&json!("working"), &json!("run-1")));
    r.place(|p| p.broken.clear());
    assert_eq!(r.call("ada", "remote_lambdas.look", json!({"connection": got["connection"], "run": got["run"]})).unwrap()["answer"], json!({"warm": 31}));
    assert_eq!(r.asked("lambdas.call").len(), 1);
}

#[test]
fn a_long_one_is_followed_and_can_be_stopped() {
    let r = Rig::connected();
    r.place(|p| p.busy = 1);
    let got = r.weather().unwrap();
    assert_eq!(got["state"], "working");
    let at = json!({"connection": got["connection"], "run": got["run"]});
    r.call("ada", "remote_lambdas.stop", at.clone()).unwrap();
    assert_eq!(r.asked("code_runs.stop"), [json!({"run": "run-1"})]);
    assert_eq!(r.call("ada", "remote_lambdas.look", at).unwrap()["state"], "done");
    assert!(r.asked("code_runs.look").iter().all(|i| i["wait_ms"].as_u64().unwrap_or(0) <= 50_000), "less than a proxy waits");
}

#[test]
fn who_wants_to_look_up_in_between_waits_less() {
    let r = Rig::connected();
    r.place(|p| p.busy = 2);
    let got = r.call("ada", "remote_lambdas.call", json!({"lambda": r.id("weather-now"), "wait_ms": 1500})).unwrap();
    r.call("ada", "remote_lambdas.look", json!({"connection": got["connection"], "run": got["run"], "wait_ms": 700})).unwrap();
    let waits: Vec<u64> = r.asked("code_runs.look").iter().map(|i| i["wait_ms"].as_u64().unwrap()).collect();
    assert_eq!(waits, [1500, 700]);
}

#[test]
fn what_is_refused_there_is_said_in_plain_words() {
    let r = Rig::connected();
    r.change(|l| l["state"] = json!("not_tried"));
    let e = r.weather().unwrap_err();
    assert!(e.message.contains("Try it for real"), "{}", e.message);
    assert_eq!(why(e), "remote_lambdas.owner_first");
    let id = r.id("weather-now");
    r.place(|p| p.lambdas.remove(0));
    assert_eq!(why(r.call("ada", "remote_lambdas.call", json!({"lambda": id})).unwrap_err()), "remote_lambdas.gone");
    assert_eq!(r.known().len(), 1, "the list knows it too");
}

#[test]
fn nobody_else_reaches_it_and_learns_nothing() {
    let r = Rig::connected();
    let (id, c) = (r.id("weather-now"), r.known()[0]["connection"].clone());
    assert!(r.call("sam", "remote_lambdas.list", json!({})).unwrap()["lambdas"].as_array().unwrap().is_empty());
    let not_there = r.call("sam", "remote_lambdas.call", json!({"lambda": "nothing-like-this"})).unwrap_err();
    let hidden = r.call("sam", "remote_lambdas.call", json!({"lambda": id})).unwrap_err();
    assert_eq!((hidden.category, hidden.message.clone(), why(hidden)), (not_there.category, not_there.message.clone(), why(not_there)));
    for op in ["look", "stop"] {
        assert_eq!(why(r.call("sam", &format!("remote_lambdas.{op}"), json!({"connection": c, "run": "run-1"})).unwrap_err()), "remote_lambdas.not_connected");
    }
    assert!(r.asked("lambdas.call").is_empty() && r.asked("code_runs.stop").is_empty());
}

#[test]
fn the_key_is_told_to_nobody_but_the_place() {
    let r = Rig::new();
    let mut seen = vec![r.connect(PLACE, KEY).unwrap().to_string()];
    r.place(|p| p.ends = json!({"state": "failed", "log": KEY, "why": KEY}));
    seen.push(r.weather().unwrap().to_string());
    r.change(|l| l["about"] = json!(KEY));
    seen.push(r.call("ada", "remote_lambdas.refresh", json!({})).unwrap().to_string());
    seen.push(json!(r.known()).to_string());
    let id = r.id("weather-now");
    seen.push(r.act(&id, "").to_string());
    r.place(|p| p.closed = true);
    let e = r.weather().unwrap_err();
    seen.push(format!("{e:?}"));
    assert_eq!(why(e), "remote_lambdas.needs_key");
    let list = r.call("ada", "connections.list", json!({})).unwrap();
    assert_eq!(list["connections"][0]["status"], "needs_key");
    seen.push(list.to_string());
    for s in seen {
        assert!(!s.contains(KEY), "{s}");
    }
    r.place(|p| {
        for (q, _) in &p.asked {
            assert!(q.url.starts_with(PLACE) && !q.follow && !q.url.contains(KEY) && !String::from_utf8_lossy(q.body.as_deref().unwrap_or_default()).contains(KEY));
        }
    });
}

#[test]
fn only_a_place_with_lambdas_is_connected_and_only_over_https() {
    let r = Rig::new();
    let no = |a: &str, k: &str| why(r.connect(a, k).unwrap_err());
    for bad in ["http://lambdas.example.com", "https://ada:pw@lambdas.example.com", "https://lambdas.example.com/?key=1", "not an address"] {
        assert_eq!(no(bad, KEY), "remote_lambdas.bad_address", "{bad}");
    }
    assert!(r.place(|p| p.asked.is_empty()));
    assert_eq!(no(PLACE, "wrong"), "remote_lambdas.bad_key");
    r.place(|p| p.says = vec![("lambdas.list", 200, "<html>a shop</html>".into())]);
    assert_eq!(no(PLACE, KEY), "remote_lambdas.not_a_place");
    r.place(|p| (p.says.clear(), p.broken.push("lambdas.list")));
    assert_eq!(no(PLACE, KEY), "remote_lambdas.away");
    assert_eq!((r.0.stored_secrets().unwrap().all, r.known().len()), (0, 0));
}

#[test]
fn removing_the_connection_forgets_the_key_and_the_lambdas() {
    let r = Rig::connected();
    let id = r.id("weather-now");
    let c = r.call("ada", "connections.list", json!({})).unwrap()["connections"][0]["id"].clone();
    r.call("ada", "connections.disconnect", json!({"id": c})).unwrap();
    assert_eq!((r.0.stored_secrets().unwrap().all, r.known().len()), (0, 0));
    assert_eq!(why(r.call("ada", "remote_lambdas.call", json!({"lambda": id})).unwrap_err()), "remote_lambdas.none");
}

#[test]
fn an_action_calls_one_and_waits_for_its_end() {
    let r = Rig::connected();
    let id = r.id("weather-now");
    r.place(|p| p.busy = 2);
    assert_eq!(r.act(&id, "{\"city\": \"Riyadh\"}")["status"], "done");
    assert_eq!(r.asked("lambdas.call")[0]["input"], json!({"city": "Riyadh"}));
    // without words there is no input
    r.act(&r.id("sum"), "");
    assert!(r.asked("lambdas.call")[1].get("input").is_none());
    // one that does not end well says so in the list of what was done
    r.place(|p| p.ends = json!({"state": "failed", "why": "ValueError: no such city"}));
    let got = r.act(&id, "{\"city\": \"?\"}");
    assert_eq!(got["status"], "failed");
    assert!(got["why"].as_str().unwrap().contains("no such city"));
    // a slip of the pen calls nothing
    let before = r.asked("lambdas.call").len();
    assert_eq!(r.act(&id, "{city: Riyadh}")["status"], "failed");
    assert_eq!(r.asked("lambdas.call").len(), before);
}

#[test]
fn a_rule_takes_the_answer_from_there() {
    let r = Rig::connected();
    let _on = r.0.start_services().unwrap();
    r.call("ada", "triggers.save", json!({"name": "Tell me", "event": "remote_lambdas.answered", "only": [{"field": "name", "is": "is", "value": "weather-now"}], "action": "bell.ring", "input": {"text": "{name} says {answer}"}})).unwrap();
    r.call("ada", "triggers.save", json!({"name": "Bad news", "event": "remote_lambdas.failed", "action": "bell.ring", "input": {"text": "{name} failed: {why}"}})).unwrap();
    // somebody else's rule hears nothing of it
    r.call("sam", "triggers.save", json!({"name": "Nosy", "event": "remote_lambdas.answered", "action": "bell.ring", "input": {"text": "{answer}"}})).unwrap();
    let heard = |n: usize| {
        let until = Instant::now() + Duration::from_secs(10);
        while r.2 .0.lock().unwrap().len() < n && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        r.2 .0.lock().unwrap().clone()
    };
    let id = r.id("weather-now");
    r.act(&id, "{\"city\": \"Riyadh\"}");
    assert_eq!(heard(1), ["ada: weather-now says {\"warm\":31}"]);
    r.place(|p| p.ends = json!({"state": "failed", "why": "no such city"}));
    r.act(&id, "");
    assert_eq!(heard(2)[1], "ada: weather-now failed: no such city");
    // one that was not even called is bad news too
    r.change(|l| l["reach"] = json!(["elsewhere.example"]));
    r.act(&id, "");
    assert!(heard(3)[2].contains("elsewhere.example"));
}

#[test]
fn a_long_answer_is_cut_and_says_so() {
    let r = Rig::connected();
    r.place(|p| p.ends = json!({"answer": "ع".repeat(60_000), "files": [{"name": "chart.png", "type": "image/png", "size": 10, "pieces": 1}]}));
    let got = r.weather().unwrap();
    assert_eq!(got["cut"], true);
    assert!(got["answer"].as_str().unwrap().len() <= 40_000);
    assert_eq!(got["files"], json!([{"name": "chart.png", "type": "image/png", "size": 10, "pieces": 1}]));
}
