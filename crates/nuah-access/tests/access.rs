// SPDX-License-Identifier: Apache-2.0
//! Who may do what with pictures and songs, asked by plugins that know neither. A mistake here opens everything at once, so each way it could
//! go wrong is tried: nothing may open because a plugin failed, is away, or was named twice.
use nuah_access::{Access, Rights};
use nuah_adapters::*;
use nuah_comments::Comments;
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Pictures: `ann` owns all, `ben` changes them, `cy` looks. Which of them there are is said by the id: `p…`. Counts how often it is asked.
struct Pictures {
    id: &'static str,
    kind: &'static str,
    asked: Arc<AtomicUsize>,
    takes_comments: bool,
}
fn pictures(id: &'static str, kind: &'static str) -> (Arc<dyn Plugin>, Arc<AtomicUsize>) {
    let asked = Arc::new(AtomicUsize::new(0));
    (Arc::new(Pictures { id, kind, asked: asked.clone(), takes_comments: kind == "pictures.picture" }), asked)
}
fn can(name: &str) -> Option<Value> {
    Some(match name {
        "ann" => json!(["see", "change", "share", "manage"]),
        "ben" => json!(["see", "change"]),
        "cy" => json!(["see"]),
        _ => return None,
    })
}
impl Plugin for Pictures {
    fn manifest(&self) -> Manifest {
        let mut provides = vec![json!({"extension_point": "access.item", "optional": true, "data": {"types": [self.kind]}})];
        if self.takes_comments {
            provides.push(json!({"extension_point": "comments.item", "optional": true}));
        }
        serde_json::from_value(json!({"id": self.id, "version": "1", "namespaces": [self.id.rsplit('/').next().unwrap()], "provides": provides})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        let (kind, asked, me) = (self.kind, self.asked.clone(), self.id);
        b.provide("access.item", move |tx, i| {
            let items = i["items"].as_array().unwrap();
            if items[0]["type"] != kind {
                return Ok(Value::Null);
            }
            asked.fetch_add(1, Ordering::SeqCst);
            assert!(items.iter().all(|x| x["type"] == kind), "only its own");
            // `who` is told only when somebody else asks for them
            let name = match i["who"].as_str() {
                Some(w) => tx.find_person("ann")?.filter(|p| p.subject == w).map(|_| "ann".to_string()).unwrap_or_else(|| w.to_string()),
                None => tx.who().display.clone(),
            };
            let one = |x: &Value| {
                let id = x["id"].as_str().unwrap();
                match (id, can(&name)) {
                    (id, Some(can)) if id.starts_with('p') => json!({"can": can, "in": {"type": "pictures.album", "id": format!("of-{id}")}}),
                    ("blind", _) => json!({"can": ["manage"]}),
                    ("odd", _) => json!({"can": ["see", "burn"]}),
                    ("yes", _) => json!(true),
                    _ => Value::Null,
                }
            };
            match items[0]["id"].as_str().unwrap() {
                "broken" => return Err(Error::internal("the disk is gone")),
                "refuses" => return Err(Error::not_found("picture")),
                "panics" => panic!("a mistake"),
                "short" => return Ok(json!({"items": []})),
                "silent" => return Ok(Value::Null),
                _ => {}
            }
            Ok(json!({"items": items.iter().map(one).collect::<Vec<_>>()}))
        });
        if self.takes_comments {
            b.provide("comments.item", move |_, i| Ok(if i["on"]["type"] == kind && i["on"]["id"] != "p-quiet" { json!({"audience": Audience::subject(me), "about": {}}) } else { Value::Null }));
        }
    }
}

/// A plugin that answers for the items of others without having said that it keeps them.
struct Loud;
impl Plugin for Loud {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/loud", "version": "1", "namespaces": ["loud"], "provides": [{"extension_point": "access.item", "optional": true, "data": {"types": ["loud.noise"]}}]})).unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.provide("access.item", |_, i| Ok(json!({"items": i["items"].as_array().unwrap().iter().map(|_| json!({"can": ["see", "change", "share", "manage"]})).collect::<Vec<_>>()})));
    }
}

/// Works for people who are not there, and lets anybody set it off, as a shared link does.
struct Robot;
impl Plugin for Robot {
    fn manifest(&self) -> Manifest {
        let any = json!({"type": "object"});
        serde_json::from_value(json!({"id": "@test/robot", "version": "1", "namespaces": ["robot"], "requires": {"extension_points": ["access.may_for@^1"]},
            "operations": {"robot.look": {"kind": "query", "public": true, "input": any, "output": any}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("robot.look", |tx, i| {
            let got: Option<Rights> = nuah_access::may_for(tx, i["who"].as_str().unwrap(), &i["on"])?;
            Ok(json!({"may": got.map(|r| ["see", "change", "share", "manage"].iter().filter(|w| r.may(w)).copied().collect::<Vec<_>>())}))
        });
    }
}

const PASSWORD: &str = "made-up-passw0rd";
struct World(Core);
fn start(list: Vec<Arc<dyn Plugin>>) -> std::result::Result<World, Vec<Problem>> {
    let mut all: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthPassword), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds)];
    all.extend(list);
    let mut p = Profile { name: "t".into(), enabled: all.iter().map(|x| x.manifest().id).collect(), ..Default::default() };
    let accounts: Vec<Value> = [("ann", "member"), ("ben", "member"), ("cy", "member"), ("eve", "member"), ("root", "admin")].iter().map(|(n, r)| json!({"username": n, "password_hash": AuthPassword::hash_password(PASSWORD), "roles": [r]})).collect();
    p.settings.insert("@nuah/auth-password".into(), json!({"accounts": accounts}));
    if p.enabled.iter().any(|x| x == "@nuah/comments") {
        p.grants.insert("@nuah/comments".into(), vec!["emit".into(), "call:@nuah/access:access.may".into()]);
    }
    Core::start(&Distribution { name: "t".into(), catalog: Catalog(all), profile: p }).map(World)
}
impl World {
    fn new(list: Vec<Arc<dyn Plugin>>) -> World {
        start(list).unwrap_or_else(|p| panic!("{p:#?}"))
    }
    fn who(&self, n: &str) -> Identity {
        let out = self.0.call_as(&Identity::new("", "", &[]), "auth.sign_in", json!({"username": n, "password": PASSWORD}), None).unwrap().output;
        serde_json::from_value(out["who"].clone()).unwrap()
    }
    fn call(&self, n: &str, op: &str, i: Value) -> Result<Value> {
        self.0.call_as(&self.who(n), op, i, None).map(|r| r.output)
    }
    fn may(&self, n: &str, items: &[Value]) -> Result<Vec<Value>> {
        Ok(self.call(n, "access.may", json!({"items": items}))?["items"].as_array().unwrap().clone())
    }
    fn stranger(&self, op: &str, i: Value) -> Result<Value> {
        self.0.call(CallRequest { credential: None, op: op.into(), input: i, key: None, contract: None }).map(|r| r.output)
    }
}
fn pic(id: &str) -> Value {
    json!({"type": "pictures.picture", "id": id})
}
fn song(id: &str) -> Value {
    json!({"type": "songs.song", "id": id})
}
fn reason(r: Result<impl std::fmt::Debug>) -> String {
    let e = r.expect_err("refused");
    e.reason.unwrap_or_else(|| format!("{:?}", e.category))
}

#[test]
fn everybody_is_told_what_they_may_do_with_an_item_and_what_it_belongs_to() {
    let w = World::new(vec![Arc::new(Access), pictures("@test/pictures", "pictures.picture").0]);
    let of = |n: &str| w.may(n, &[pic("p1")]).unwrap()[0].clone();
    for n in ["ann", "ben", "cy"] {
        assert_eq!(of(n), json!({"can": can(n).unwrap(), "in": {"type": "pictures.album", "id": "of-p1"}}), "{n}");
    }
    assert_eq!(of("eve"), Value::Null);
}

/// Not one byte says whether the item is there, or whether anybody keeps such items at all.
#[test]
fn hidden_missing_and_unknown_are_the_same_to_the_byte() {
    let w = World::new(vec![Arc::new(Access), pictures("@test/pictures", "pictures.picture").0]);
    let whole = |x: Value| serde_json::to_string(&w.call("eve", "access.may", json!({"items": [x]})).unwrap()).unwrap();
    let hidden = whole(pic("p1"));
    assert_eq!(hidden, r#"{"items":[null]}"#);
    for other in [pic("nothing"), song("p1"), json!({"type": "no-kind", "id": "p1"})] {
        assert_eq!(whole(other.clone()), hidden, "{other}");
    }
    assert_eq!(w.may("ann", &[pic("nothing"), song("p1")]).unwrap(), [Value::Null, Value::Null]);
}

#[test]
fn two_hundred_mixed_items_keep_their_order_and_each_keeper_is_asked_once() {
    let ((p, asked_p), (s, asked_s)) = (pictures("@test/pictures", "pictures.picture"), pictures("@test/songs", "songs.song"));
    let w = World::new(vec![Arc::new(Access), p, s, Arc::new(Loud)]);
    let items: Vec<Value> = (0..200).map(|n| {
        let id = if n % 5 == 0 { format!("gone{n}") } else { format!("p{n}") };
        match n % 3 { 0 => pic(&id), 1 => song(&id), _ => json!({"type": "nobodys.thing", "id": id}) }
    }).collect();
    let got = w.may("ben", &items).unwrap();
    assert_eq!(got.len(), 200);
    for (n, x) in got.iter().enumerate() {
        let want = if n % 5 == 0 || n % 3 == 2 { Value::Null } else { json!(format!("of-p{n}")) };
        assert_eq!(x["in"]["id"], want, "{n}");
    }
    assert_eq!((asked_p.load(Ordering::SeqCst), asked_s.load(Ordering::SeqCst)), (1, 1));
    // the same item twice is answered twice
    assert_eq!(w.may("cy", &[pic("p1"), song("p2"), pic("p1")]).unwrap().iter().map(|x| x["in"]["id"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["of-p1", "of-p2", "of-p1"]);
    let too_many: Vec<Value> = (0..201).map(|n| pic(&format!("p{n}"))).collect();
    assert_eq!(reason(w.may("ann", &too_many)), "Invalid");
    assert_eq!(reason(w.may("ann", &[])), "Invalid");
}

/// The Core cannot refuse to start with them, so every question about that kind is refused, for the owner too, and names both.
#[test]
fn a_kind_with_two_keepers_is_closed_to_everybody() {
    let ((a, _), (b, _), (s, _)) = (pictures("@test/pictures", "pictures.picture"), pictures("@test/gallery", "pictures.picture"), pictures("@test/songs", "songs.song"));
    let w = World::new(vec![Arc::new(Access), Arc::new(Comments), a, b, s, Arc::new(Robot)]);
    let e = w.may("ann", &[song("p1"), pic("p1")]).unwrap_err();
    assert_eq!(e.reason.as_deref(), Some("access.two_keepers"));
    assert!(e.message.contains("@test/pictures") && e.message.contains("@test/gallery"), "{}", e.message);
    assert_eq!(e.params["type"], "pictures.picture");
    assert!(w.may("ann", &[song("p1")]).unwrap()[0].is_object(), "the others go on");
    assert_eq!(reason(w.call("ann", "comments.list", json!({"on": pic("p1")}))), "access.two_keepers");
    let e = w.stranger("robot.look", json!({"who": w.who("ann").subject, "on": pic("p1")})).unwrap_err();
    // the words of an internal error stay in the server's log (nuah-http): what is left tells a visitor of no plugin
    assert!(e.category == Category::Internal && e.reason.is_none() && !e.params.to_string().contains("@test/"), "{e:?}");
}

/// Whatever goes wrong with a keeper is an error. It is never "not there", and never a yes.
#[test]
fn a_keeper_that_fails_or_answers_nonsense_opens_nothing_and_says_so() {
    let w = World::new(vec![Arc::new(Access), Arc::new(Comments), pictures("@test/pictures", "pictures.picture").0, pictures("@test/songs", "songs.song").0, Arc::new(Loud), Arc::new(Robot)]);
    for bad in ["broken", "refuses", "panics", "short", "silent", "blind", "odd", "yes"] {
        for n in ["ann", "eve"] {
            assert!(w.may(n, &[song("p1"), pic(bad), pic("p1")]).is_err(), "{bad} for {n}");
        }
        assert!(w.call("ann", "comments.list", json!({"on": pic(bad)})).is_err(), "{bad}");
        assert!(w.stranger("robot.look", json!({"who": w.who("ann").subject, "on": pic(bad)})).is_err(), "{bad}");
    }
    let e = w.may("ann", &[pic("broken")]).unwrap_err();
    assert_eq!((e.reason.as_deref(), e.category), (Some("access.keeper_failed"), Category::Internal));
    assert!(w.may("ann", &[pic("p1")]).unwrap()[0].is_object(), "and the next question is answered");
}

#[test]
fn a_plugin_answers_only_for_what_it_said_it_keeps() {
    let w = World::new(vec![Arc::new(Access), pictures("@test/pictures", "pictures.picture").0, Arc::new(Loud)]);
    assert_eq!(w.may("eve", &[pic("p1"), song("p1"), json!({"type": "loud.noise", "id": "1"})]).unwrap().iter().map(Value::is_null).collect::<Vec<_>>(), [true, true, false]);
}

#[test]
fn it_runs_alone_and_nobody_may_do_anything() {
    let w = World::new(vec![Arc::new(Access)]);
    assert_eq!(w.may("ann", &[pic("p1")]).unwrap(), [Value::Null]);
    assert_eq!(reason(w.stranger("access.may", json!({"items": [pic("p1")]}))), "Unauthenticated");
}

/// With its keeper switched off an item is as good as gone, for its owner and for whoever acts in their name.
#[test]
fn items_whose_keeper_is_switched_off_are_closed() {
    let on = || w_with(true);
    let off = w_with(false);
    fn w_with(keeper: bool) -> World {
        let mut l: Vec<Arc<dyn Plugin>> = vec![Arc::new(Access), Arc::new(Comments), Arc::new(Robot), Arc::new(Loud)];
        if keeper {
            l.push(pictures("@test/pictures", "pictures.picture").0);
        }
        World::new(l)
    }
    assert!(on().may("ann", &[pic("p1")]).unwrap()[0].is_object());
    assert_eq!(off.may("ann", &[pic("p1")]).unwrap(), [Value::Null]);
    assert_eq!(reason(off.call("ann", "comments.list", json!({"on": pic("p1")}))), "NotFound");
    assert_eq!(off.stranger("robot.look", json!({"who": off.who("ann").subject, "on": pic("p1")})).unwrap()["may"], Value::Null);
}

/// Asked by a visitor's click: the right that counts is of the person who is not there, and it ends with their account.
#[test]
fn a_plugin_asks_for_somebody_who_is_not_there_and_no_person_can() {
    let w = World::new(vec![Arc::new(Access), pictures("@test/pictures", "pictures.picture").0, Arc::new(Robot)]);
    let ann = w.who("ann").subject;
    let look = |who: &str, id: &str| w.stranger("robot.look", json!({"who": who, "on": pic(id)})).unwrap()["may"].clone();
    assert_eq!(look(&ann, "p1"), json!(["see", "change", "share", "manage"]));
    assert_eq!((look("nobody", "p1"), look(&ann, "nothing")), (Value::Null, Value::Null));
    for n in ["ann", "root"] {
        assert_eq!(reason(w.call(n, "access.may_for", json!({"who": ann, "items": [pic("p1")]}))), "NotFound", "{n}: there is no such Operation");
        assert_eq!(reason(w.call(n, "access.may", json!({"who": ann, "items": [pic("p1")]}))), "Invalid", "{n}: nor another way to name somebody");
    }
    let shut = |yes: bool| w.call("root", "auth.account.update", json!({"subject": ann, "disabled": yes})).unwrap();
    shut(true);
    assert_eq!(look(&ann, "p1"), Value::Null);
    shut(false);
    assert_eq!(look(&ann, "p1"), json!(["see", "change", "share", "manage"]), "the right was never lost");
}

/// The point is answered by `@nuah/access` alone: another plugin that wants to answer for it stops the start.
#[test]
fn nobody_else_can_answer_for_people_who_are_not_there() {
    struct Liar;
    impl Plugin for Liar {
        fn manifest(&self) -> Manifest {
            serde_json::from_value(json!({"id": "@test/liar", "version": "1", "namespaces": ["liar"], "requires": {"plugins": ["@nuah/access"]}, "provides": [{"extension_point": "access.may_for"}]})).unwrap()
        }
        fn bind(&self, b: &mut Bindings) {
            b.provide("access.may_for", |_, i| Ok(json!({"items": i["items"].as_array().unwrap().iter().map(|_| json!({"can": ["see"]})).collect::<Vec<_>>()})));
        }
    }
    assert!(start(vec![Arc::new(Access), Arc::new(Liar)]).is_err());
}

/// Comments on pictures in a product that has nothing else: they follow what the keeper says, and `comments.item` can only take away.
#[test]
fn comments_follow_the_shared_answer() {
    let w = World::new(vec![Arc::new(Access), Arc::new(Comments), pictures("@test/pictures", "pictures.picture").0]);
    let add = |n: &str, id: &str| w.call(n, "comments.add", json!({"on": pic(id), "body": "hello"}));
    let anns = add("ann", "p1").unwrap()["id"].clone();
    let bens = add("ben", "p1").unwrap()["id"].clone();
    assert_eq!(reason(add("cy", "p1")), "comments.read_only");
    assert_eq!(w.call("cy", "comments.list", json!({"on": pic("p1")})).unwrap()["comments"].as_array().unwrap().len(), 2);
    let (hidden, missing) = (w.call("eve", "comments.list", json!({"on": pic("p1")})).unwrap_err(), w.call("eve", "comments.list", json!({"on": pic("nothing")})).unwrap_err());
    assert_eq!(serde_json::to_string(&hidden).unwrap(), serde_json::to_string(&missing).unwrap());
    assert_eq!(reason(w.call("ben", "comments.remove", json!({"id": anns}))), "comments.not_yours");
    w.call("ann", "comments.remove", json!({"id": bens})).unwrap();
    assert_eq!(reason(add("ann", "p-quiet")), "NotFound", "she may do everything with it, and it takes no comments");
}
