// SPDX-License-Identifier: Apache-2.0
//! Pictures shared by link. This plugin knows no picture: a made-up plugin keeps them and says who may share one and what a reader sees.
use nuah_adapters::*;
use nuah_kernel::*;
use nuah_sharing::Sharing;
use serde_json::{json, Value};
use std::sync::Arc;

const PICS: &str = "pics.pictures";

/// Pictures with an owner; one may hang under another. Links to one with a keeper belong to it: the keeper looks after them all. One that hung
/// in a room and was deleted is asked about through the room, which only its owner sees.
struct Pics;
fn picture(d: &Doc) -> Value {
    json!({"id": d.id, "rev": d.rev, "about": {"title": d.body["title"]}, "data": {"words": d.body["words"]}})
}
impl Plugin for Pics {
    fn manifest(&self) -> Manifest {
        let any = json!({"type": "object"});
        serde_json::from_value(json!({"id": "@test/pics", "version": "1", "namespaces": ["pics"], "requires": {"capabilities": ["emit"]},
            "provides": [{"extension_point": "access.item", "optional": true, "data": {"types": ["pics.picture", "pics.room"]}}, {"extension_point": "sharing.item", "optional": true, "data": {"types": ["pics.picture"], "ends": [{"kind": "pics.burned", "type": "pics.picture", "path": "picture"}]}}],
            "data": {"schema": {"version": 1, "collections": {PICS: {"type": "object", "x-refs": "complete", "properties": {"title": {"type": "string"}, "words": {"type": "string"}, "owner": {"type": "string"}, "keeper": {"type": "string"}, "looker": {"type": "string"}, "under": {"type": "string", "index": true}}}}}},
            "events": {"pics.burned": {}},
            "operations": {"pics.save": {"kind": "command", "input": any, "output": any}, "pics.remove": {"kind": "command", "input": any, "output": any}, "pics.burn": {"kind": "command", "input": any, "output": any}}}))
        .unwrap()
    }
    fn bind(&self, b: &mut Bindings) {
        b.op("pics.save", |tx, i| {
            let id = i["id"].as_str().unwrap().to_string();
            let mut body = tx.get(PICS, &id)?.map_or(json!({"owner": tx.who().subject, "words": "", "title": ""}), |d| d.body);
            body.as_object_mut().unwrap().extend(i["set"].as_object().unwrap().clone());
            tx.put(PICS, &id, body, Expect::Any)?;
            Ok(json!({}))
        });
        b.op("pics.remove", |tx, i| tx.delete(PICS, i["id"].as_str().unwrap()).map(|_| json!({})));
        b.op("pics.burn", |tx, i| {
            tx.delete(PICS, i["id"].as_str().unwrap())?;
            tx.emit("pics.burned", Audience::subject("nobody"), json!({"picture": i["id"]}))?;
            Ok(json!({}))
        });
        b.provide("access.item", |tx, i| who_may(tx, i));
        b.provide("sharing.item", |tx, i| {
            if i["on"]["type"] != "pics.picture" {
                return Ok(Value::Null);
            }
            let Some(d) = tx.get(PICS, i["on"]["id"].as_str().unwrap())? else {
                let mut said = json!({"gone": true});
                if let Some(room) = i["options"]["room"].as_str() {
                    said["in"] = json!({"type": "pics.room", "id": room});
                }
                return Ok(if i["ask"] == "stands" { said } else { Value::Null });
            };
            let common = d.body["keeper"].is_string();
            Ok(match i["ask"].as_str().unwrap() {
                "about" if i["options"]["frame"] == "none" => Value::Null,
                "about" => json!({"title": d.body["title"], "one": d.body["title"] == "Single", "common": common}),
                "stands" => json!({"common": common}),
                "copy" => {
                    let mut all = vec![d.clone()];
                    if i["options"]["children"] == true {
                        all.extend(tx.query(PICS, &Query::new().eq("under", d.id.as_str()).limit(1000))?.items);
                    }
                    if d.body["title"] == "Huge" {
                        all = vec![d.clone(); 2001];
                    }
                    let shows: Vec<Value> = all.iter().map(|d| json!({"type": "pics.picture", "id": d.id})).collect();
                    json!({"parts": all.iter().map(picture).collect::<Vec<_>>(), "home": d.id, "shows": shows, "about": {"wall": "north"}})
                }
                "file" => json!({"name": "it.png", "type": "image/png", "data": "AAAA"}),
                _ => Value::Null,
            })
        });
    }
}

/// Who may do what with pictures and rooms, about whoever asks or somebody who is not there.
fn who_may(tx: &mut Tx, i: Value) -> Result<Value> {
    let (items, who) = (i["items"].as_array().unwrap(), i["who"].as_str().unwrap_or(&tx.who().subject).to_string());
    if !items[0]["type"].as_str().unwrap().starts_with("pics.") {
        return Ok(Value::Null);
    }
    if tx.get(PICS, "down")?.is_some() {
        return Err(Error::internal("no disk"));
    }
    let mut out = vec![];
    for x in items {
        let id = x["id"].as_str().unwrap();
        if x["type"] == "pics.room" {
            out.push(if id == format!("room of {who}") { json!({"can": ["see"]}) } else { Value::Null });
            continue;
        }
        let d = tx.get(PICS, id)?;
        let is = |k: &str| d.as_ref().is_some_and(|d| d.body[k] == who.as_str());
        out.push(match () {
            _ if is("keeper") => json!({"can": ["see", "share", "manage"]}),
            _ if is("owner") => json!({"can": ["see", "change", "share", "manage"]}),
            _ if is("looker") => json!({"can": ["see"]}),
            _ => Value::Null,
        });
    }
    Ok(json!({"items": out}))
}

struct World {
    core: Core,
}
const PASSWORD: &str = "made-up-passw0rd";
fn profile(list: &[Arc<dyn Plugin>]) -> Profile {
    let mut p = Profile { name: "t".into(), enabled: list.iter().map(|p| p.manifest().id).collect(), ..Default::default() };
    p.grants.insert("@nuah/sharing".into(), ["emit", "call:@nuah/access:access.may", "event:@test/pics:pics.burned"].map(String::from).into());
    p.grants.insert("@test/pics".into(), vec!["emit".into()]);
    p.permissions.insert("sharing.import".into(), vec!["mover".into()]);
    p
}
fn start(list: Vec<Arc<dyn Plugin>>, mut p: Profile) -> Core {
    if p.enabled.iter().any(|e| e == "@nuah/auth-password") {
        let accounts: Vec<Value> = [("ann", "member"), ("ben", "member"), ("cy", "member"), ("root", "admin")].iter().map(|(n, r)| json!({"username": n, "password_hash": AuthPassword::hash_password(PASSWORD), "roles": [r]})).collect();
        p.settings.insert("@nuah/auth-password".into(), json!({"accounts": accounts}));
    }
    if !p.enabled.iter().any(|e| e == "@test/pics") {
        p.grants.remove("@test/pics");
        p.grants.insert("@nuah/sharing".into(), vec!["emit".into(), "call:@nuah/access:access.may".into()]);
    }
    Core::start(&Distribution { name: "t".into(), catalog: Catalog(list), profile: p }).unwrap_or_else(|p| panic!("{:#?}", p.iter().map(|x| &x.message).collect::<Vec<_>>()))
}
fn parts(auth: Arc<dyn Plugin>, pics: bool) -> Vec<Arc<dyn Plugin>> {
    let mut l: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), auth, Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(nuah_access::Access), Arc::new(Sharing::default())];
    if pics {
        l.push(Arc::new(Pics));
    }
    l
}
impl World {
    /// People with accounts, and pictures.
    fn new() -> World {
        let l = parts(Arc::new(AuthPassword), true);
        let p = profile(&l);
        World { core: start(l, p) }
    }
    fn who(&self, n: &str) -> Identity {
        let out = self.core.call_as(&Identity::new("", "", &[]), "auth.sign_in", json!({"username": n, "password": PASSWORD}), None).unwrap().output;
        serde_json::from_value(out["who"].clone()).unwrap()
    }
    fn call(&self, w: &Identity, op: &str, i: Value) -> Result<Value> {
        self.core.call_as(w, op, i, None).map(|r| r.output)
    }
    fn ok(&self, w: &Identity, op: &str, i: Value) -> Value {
        self.call(w, op, i.clone()).unwrap_or_else(|e| panic!("{op} {i}: {e}"))
    }
    /// A stranger's browser: no sign-in at all.
    fn stranger(&self, op: &str, i: Value) -> Result<Value> {
        self.core.call(CallRequest { credential: None, op: op.into(), input: i, key: None, contract: None }).map(|r| r.output)
    }
    fn save(&self, w: &Identity, id: &str, set: Value) {
        self.ok(w, "pics.save", json!({"id": id, "set": set}));
    }
    fn share(&self, w: &Identity, id: &str, more: Value) -> Value {
        let mut i = json!({"on": pic(id)});
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.ok(w, "sharing.create", i)
    }
    fn words(&self, link: &Value) -> String {
        self.stranger("sharing.open", json!({"id": link["id"]})).unwrap()["part"]["data"]["words"].as_str().unwrap().into()
    }
}
fn pic(id: &str) -> Value {
    json!({"type": "pics.picture", "id": id})
}
fn reason(r: Result<Value>) -> String {
    let e = r.expect_err("refused");
    e.reason.unwrap_or_else(|| format!("{:?}", e.category))
}
fn mover() -> Identity {
    Identity::new("m", "m", &["mover"])
}

/// What someone can do: Ann shares a picture with a PIN, and a stranger who has it sees the picture.
#[test]
fn a_picture_shared_with_a_pin_is_opened_by_a_stranger_who_has_it() {
    let w = World::new();
    let ann = w.who("ann");
    w.save(&ann, "p1", json!({"title": "Sea", "words": "waves"}));
    let l = w.share(&ann, "p1", json!({"audience": "pin"}));
    let pin = l["pin"].as_str().unwrap();
    assert!(pin.len() >= 8);
    for _ in 0..2 {
        let got = w.stranger("sharing.open", json!({"id": l["id"], "pin": pin})).unwrap();
        assert_eq!((&got["link"]["title"], &got["parts"][0]["about"]["title"], &got["part"]["data"]["words"]), (&json!("Sea"), &json!("Sea"), &json!("waves")));
        assert!(!got.to_string().contains(pin) && !got.to_string().contains(ann.subject.as_str()), "neither the PIN nor who shared it: {got}");
    }
    let f = w.stranger("sharing.file", json!({"id": l["id"], "pin": pin, "item": pic("p1")})).unwrap();
    assert_eq!(f["data"], "AAAA");
}

/// What must be refused: every one of these is told no, and neither the title nor how many parts there are.
#[test]
fn a_wrong_pin_a_revoked_link_and_someone_not_named_are_refused_and_told_nothing() {
    let w = World::new();
    let (ann, ben, cy) = (w.who("ann"), w.who("ben"), w.who("cy"));
    w.save(&ann, "p1", json!({"title": "Sea", "words": "waves"}));
    let pin = w.share(&ann, "p1", json!({"audience": "pin", "pin": "12345678"}));
    let named = w.share(&ann, "p1", json!({"audience": "people", "people": ["ben"]}));
    let gone = w.share(&ann, "p1", json!({}));
    w.ok(&ann, "sharing.revoke", json!({"id": gone["id"]}));
    let refused = [
        (w.stranger("sharing.open", json!({"id": pin["id"]})), "sharing.pin_required"),
        (w.stranger("sharing.open", json!({"id": pin["id"], "pin": "12345679"})), "sharing.bad_pin"),
        (w.stranger("sharing.file", json!({"id": pin["id"], "pin": "12345679", "item": pic("p1")})), "sharing.bad_pin"),
        (w.stranger("sharing.open", json!({"id": gone["id"]})), "NotFound"),
        (w.stranger("sharing.open", json!({"id": "never"})), "NotFound"),
        (w.stranger("sharing.open", json!({"id": named["id"]})), "sharing.sign_in"),
        (w.call(&cy, "sharing.open_signed", json!({"id": named["id"]})), "sharing.not_for_you"),
        (w.call(&cy, "sharing.create", json!({"on": pic("p1")})), "NotFound"),
        (w.call(&cy, "sharing.create", json!({"on": {"type": "songs.song", "id": "p1"}})), "NotFound"),
    ];
    for (got, want) in refused {
        let said = serde_json::to_string(got.as_ref().unwrap_err()).unwrap();
        assert!(!said.contains("Sea") && !said.contains("waves"), "{said}");
        assert_eq!(reason(got), want);
    }
    assert_eq!(w.ok(&ben, "sharing.open_signed", json!({"id": named["id"]}))["part"]["data"]["words"], "waves");
    assert_eq!(w.ok(&ann, "sharing.open_signed", json!({"id": named["id"]}))["part"]["data"]["words"], "waves", "whoever shared it always may");
}

/// Its sharer loses the picture: the live link stops, and so does the pinned one, until they have it again. Neither is deleted.
#[test]
fn a_link_stands_on_the_right_of_whoever_shared_it() {
    let w = World::new();
    let (ann, ben) = (w.who("ann"), w.who("ben"));
    w.save(&ann, "p1", json!({"title": "Sea", "words": "waves"}));
    let links = [w.share(&ann, "p1", json!({"mode": "live"})), w.share(&ann, "p1", json!({"mode": "pinned"}))];
    let opens = || links.iter().map(|l| w.stranger("sharing.open", json!({"id": l["id"]})).is_ok()).collect::<Vec<_>>();
    let file = |l: &Value| w.stranger("sharing.file", json!({"id": l["id"], "item": pic("p1")}));
    assert_eq!(opens(), [true, true]);
    w.save(&ann, "p1", json!({"owner": ben.subject}));
    assert_eq!(opens(), [false, false]);
    for l in &links {
        assert_eq!((reason(w.stranger("sharing.open", json!({"id": l["id"]}))), reason(file(l))), ("NotFound".into(), "NotFound".into()));
        for (op, i) in [("sharing.publish", json!({"id": l["id"]})), ("sharing.update", json!({"id": l["id"], "audience": "accounts"}))] {
            assert_eq!(reason(w.call(&ann, op, i)), "NotFound", "{op}");
        }
    }
    w.save(&ben, "p1", json!({"owner": ann.subject}));
    assert_eq!(opens(), [true, true], "nothing was lost");
    w.save(&ann, "p1", json!({"owner": ben.subject}));
    assert_eq!(w.ok(&ann, "sharing.list", json!({"on": pic("p1")}))["links"].as_array().unwrap().len(), 2, "whoever made them still knows of them");
    assert!(w.ok(&ann, "sharing.list", json!({"id": links[0]["id"]}))["links"][0]["manage"] == false);
    for l in &links {
        w.ok(&ann, "sharing.revoke", json!({"id": l["id"]}));
    }
}

/// Whoever shared it has no open account any more: their links stop at once, and stand again when the account does.
#[test]
fn a_link_of_somebody_whose_account_is_closed_opens_for_nobody() {
    let w = World::new();
    let (ann, root) = (w.who("ann"), w.who("root"));
    w.save(&ann, "p1", json!({"title": "Sea", "words": "waves"}));
    let links = [w.share(&ann, "p1", json!({"mode": "live"})), w.share(&ann, "p1", json!({"mode": "pinned"}))];
    let shut = |yes: bool| w.ok(&root, "auth.account.update", json!({"subject": ann.subject, "disabled": yes}));
    shut(true);
    for l in &links {
        assert_eq!(reason(w.stranger("sharing.open", json!({"id": l["id"]}))), "NotFound");
        assert_eq!(reason(w.stranger("sharing.file", json!({"id": l["id"], "item": pic("p1")}))), "NotFound");
    }
    shut(false);
    assert!(links.iter().all(|l| w.words(l) == "waves"), "nothing was lost");
}

/// The answer of a call is kept a day for a retry with the same key. The PIN is not in it.
#[test]
fn a_pin_is_told_once_and_not_to_a_retry() {
    let w = World::new();
    let ann = w.who("ann");
    w.save(&ann, "p1", json!({"title": "Sea"}));
    let ask = || w.core.call_as(&ann, "sharing.create", json!({"on": pic("p1"), "audience": "pin", "pin": "open-sesame"}), Some("k")).unwrap();
    assert_eq!(ask().output["pin"], "open-sesame");
    let again = ask();
    assert!(again.replayed && again.output["pin"].is_null() && again.left_out == ["pin"], "{again:?}");
}

/// A picture that is deleted is not a right that was lost: what was published of it stays, and what shows it as it is now has nothing to show.
#[test]
fn a_release_outlives_its_item_and_a_live_link_does_not() {
    let w = World::new();
    let ann = w.who("ann");
    w.save(&ann, "p1", json!({"title": "Sea", "words": "waves"}));
    let (live, pinned) = (w.share(&ann, "p1", json!({"mode": "live"})), w.share(&ann, "p1", json!({})));
    w.ok(&ann, "pics.remove", json!({"id": "p1"}));
    assert_eq!(reason(w.stranger("sharing.open", json!({"id": live["id"]}))), "NotFound");
    assert_eq!(w.words(&pinned), "waves");
    w.ok(&ann, "sharing.update", json!({"id": pinned["id"], "audience": "pin", "pin": "12345678"}));
    assert_eq!(reason(w.stranger("sharing.open", json!({"id": pinned["id"]}))), "sharing.pin_required", "it can still be closed");
    assert_eq!(reason(w.call(&ann, "sharing.publish", json!({"id": pinned["id"]}))), "NotFound", "there is nothing new to publish");
}

#[test]
fn a_pinned_link_shows_its_release_until_the_next_and_a_live_one_what_is_there_now() {
    let w = World::new();
    let ann = w.who("ann");
    w.save(&ann, "p1", json!({"title": "Sea", "words": "one"}));
    let (pinned, live) = (w.share(&ann, "p1", json!({})), w.share(&ann, "p1", json!({"mode": "live"})));
    assert_eq!((&pinned["mode"], &pinned["release"]), (&json!("pinned"), &json!(1)));
    w.save(&ann, "p1", json!({"words": "two"}));
    assert_eq!((w.words(&pinned), w.words(&live)), ("one".into(), "two".into()));
    let st = w.ok(&ann, "sharing.status", json!({"id": pinned["id"]}));
    assert_eq!((&st["current"], &st["changed"], &st["latest"]), (&json!(false), &json!(1), &json!(1)));
    w.ok(&ann, "sharing.publish", json!({"id": pinned["id"]}));
    assert_eq!(w.words(&pinned), "two");
    w.ok(&ann, "sharing.publish", json!({"id": pinned["id"], "release": 1}));
    assert_eq!(w.words(&pinned), "one");
    let all = w.ok(&ann, "sharing.releases", json!({"id": pinned["id"]}))["releases"].clone();
    assert_eq!((all.as_array().unwrap().len(), &all[1]["current"], &all[0]["current"]), (2, &json!(true), &json!(false)));
    assert_eq!(reason(w.call(&ann, "sharing.publish", json!({"id": pinned["id"], "release": 9}))), "NotFound");
    // only the last twenty are kept, and the one that is shown
    for _ in 0..25 {
        w.ok(&ann, "sharing.publish", json!({"id": pinned["id"]}));
    }
    assert_eq!(w.ok(&ann, "sharing.releases", json!({"id": pinned["id"]}))["releases"].as_array().unwrap().len(), 20);
}

#[test]
fn a_link_shows_the_parts_it_was_made_for_and_no_other() {
    let w = World::new();
    let ann = w.who("ann");
    w.save(&ann, "p1", json!({"title": "Sea", "words": "waves"}));
    w.save(&ann, "p2", json!({"title": "Boat", "words": "oars", "under": "p1"}));
    let (alone, whole) = (w.share(&ann, "p1", json!({})), w.share(&ann, "p1", json!({"options": {"children": true}})));
    let open = |l: &Value, part: Value| w.stranger("sharing.open", json!({"id": l["id"], "part": part}));
    assert_eq!(open(&whole, json!("p2")).unwrap()["part"]["data"]["words"], "oars");
    assert_eq!(reason(open(&alone, json!("p2"))), "NotFound");
    assert_eq!(reason(w.stranger("sharing.file", json!({"id": alone["id"], "item": pic("p2")}))), "NotFound");
    assert!(w.stranger("sharing.file", json!({"id": whole["id"], "item": pic("p2")})).is_ok());
    w.save(&ann, "p3", json!({"title": "Huge"}));
    assert_eq!(reason(w.call(&ann, "sharing.create", json!({"on": pic("p3")}))), "sharing.too_big");
    assert!(w.ok(&ann, "sharing.list", json!({"on": pic("p3")}))["links"].as_array().unwrap().is_empty(), "nothing half made");
}

/// The keeper of an item may let someone look after every link to it; anyone else knows of none but their own.
#[test]
fn links_are_managed_by_who_made_them_and_by_whom_the_keeper_names() {
    let w = World::new();
    let (ann, ben, cy) = (w.who("ann"), w.who("ben"), w.who("cy"));
    w.save(&ann, "p1", json!({"title": "Sea", "words": "waves", "keeper": ben.subject}));
    let l = w.share(&ann, "p1", json!({"audience": "pin"}));
    let known = |p: &Identity| w.ok(p, "sharing.list", json!({"on": pic("p1")}))["links"].as_array().unwrap().len();
    assert_eq!((known(&ann), known(&ben), known(&cy)), (1, 1, 0));
    for (op, i) in [("sharing.update", json!({"id": l["id"], "audience": "anyone"})), ("sharing.publish", json!({"id": l["id"]})), ("sharing.releases", json!({"id": l["id"]})), ("sharing.status", json!({"id": l["id"]})), ("sharing.revoke", json!({"id": l["id"]}))] {
        assert_eq!(reason(w.call(&cy, op, i)), "NotFound", "{op}");
    }
    assert!(w.ok(&ben, "sharing.open_signed", json!({"id": l["id"]}))["part"].is_object(), "who looks after it needs no PIN");
    w.ok(&ben, "sharing.revoke", json!({"id": l["id"]}));
    assert_eq!(known(&ann), 0);
}

#[test]
fn a_pin_is_told_when_it_is_set_and_kept_only_as_a_hash() {
    let w = World::new();
    let ann = w.who("ann");
    w.save(&ann, "p1", json!({"title": "Sea"}));
    let l = w.share(&ann, "p1", json!({"audience": "pin", "pin": "open-sesame"}));
    assert_eq!(l["pin"], "open-sesame");
    assert!(!w.ok(&ann, "sharing.list", json!({"on": pic("p1")})).to_string().contains("open-sesame"));
    let open = |pin: &str| w.stranger("sharing.open", json!({"id": l["id"], "pin": pin})).is_ok();
    assert!(w.ok(&ann, "sharing.update", json!({"id": l["id"], "mode": "live"}))["pin"].is_null() && open("open-sesame"), "another change leaves it");
    let new = w.ok(&ann, "sharing.update", json!({"id": l["id"], "audience": "pin", "pin": "another-one"}));
    assert_eq!((new["pin"].as_str(), open("open-sesame"), open("another-one")), (Some("another-one"), false, true));
    assert_eq!(reason(w.call(&ann, "sharing.create", json!({"on": pic("p1"), "audience": "pin", "pin": "short"}))), "Invalid");
}

#[test]
fn a_readable_name_is_one_links_own() {
    let w = World::new();
    let ann = w.who("ann");
    for p in ["p1", "Single"] {
        w.save(&ann, p, json!({"title": p, "words": "waves"}));
    }
    w.share(&ann, "p1", json!({"name": "by-the-sea"}));
    assert!(w.stranger("sharing.open", json!({"name": "by-the-sea"})).is_ok());
    let again = |n: &str| reason(w.call(&ann, "sharing.create", json!({"on": pic("p1"), "name": n})));
    assert_eq!(again("by-the-sea"), "sharing.name_taken");
    for bad in ["ab", "Sea", "www", "-x-", "a_b"] {
        assert_eq!(again(bad), "sharing.bad_name", "{bad}");
    }
    w.share(&ann, "Single", json!({}));
    assert_eq!(reason(w.call(&ann, "sharing.create", json!({"on": pic("Single")}))), "sharing.exists");
}

#[test]
fn an_item_that_ends_takes_its_links_along() {
    let w = World::new();
    let ann = w.who("ann");
    for p in ["p1", "p2"] {
        w.save(&ann, p, json!({"title": "Sea", "words": "waves"}));
    }
    let (burned, kept) = (w.share(&ann, "p1", json!({})), w.share(&ann, "p2", json!({})));
    w.ok(&ann, "pics.burn", json!({"id": "p1"}));
    while w.core.drain_listeners().unwrap() > 0 {}
    assert_eq!(reason(w.stranger("sharing.open", json!({"id": burned["id"]}))), "NotFound");
    assert_eq!(w.words(&kept), "waves");
}

/// With no sign-in, whoever reaches the address is the owner: nothing is shared until an administrator says that is fine.
#[test]
fn with_no_sign_in_an_administrator_allows_sharing_first() {
    let l = parts(Arc::new(AuthLocal), true);
    let p = profile(&l);
    let w = World { core: start(l, p) };
    let (ann, root) = (Identity::new("ann", "ann", &["member"]), Identity::new("root", "root", &["admin"]));
    w.save(&ann, "p1", json!({"title": "Sea", "words": "waves"}));
    assert_eq!(reason(w.call(&ann, "sharing.create", json!({"on": pic("p1")}))), "sharing.no_sign_in");
    assert_eq!(w.call(&ann, "sharing.acknowledge", json!({})).unwrap_err().category, Category::Denied);
    w.ok(&root, "sharing.acknowledge", json!({}));
    let l = w.share(&ann, "p1", json!({}));
    assert_eq!(w.words(&l), "waves");
    assert_eq!(reason(w.call(&ann, "sharing.create", json!({"on": pic("p1"), "audience": "accounts"}))), "sharing.no_accounts");
    w.ok(&root, "sharing.unacknowledge", json!({}));
    assert_eq!(reason(w.stranger("sharing.open", json!({"id": l["id"]}))), "NotFound");
    assert_eq!(reason(w.stranger("sharing.file", json!({"id": l["id"], "item": pic("p1")}))), "NotFound");
}

/// Nobody here keeps anything: it starts, says so, and shares nothing.
#[test]
fn alone_it_runs_and_shares_nothing() {
    let l = parts(Arc::new(AuthPassword), false);
    let p = profile(&l);
    let w = World { core: start(l, p) };
    let ann = w.who("ann");
    let o = w.ok(&ann, "sharing.options", json!({}));
    assert_eq!((&o["types"], &o["accounts"], &o["public_ok"]), (&json!([]), &json!(true), &json!(true)));
    assert_eq!(reason(w.call(&ann, "sharing.create", json!({"on": pic("p1")}))), "NotFound");
    assert_eq!(reason(w.stranger("sharing.open", json!({"id": "x"}))), "NotFound");
    // a link whose keeper is not running cannot say whether it still stands
    w.ok(&mover(), "sharing.import", moved(true, "ann"));
    assert_eq!(reason(w.stranger("sharing.open", json!({"id": "L1", "pin": "12345678"}))), "NotFound");
}

fn moved(done: bool, by: &str) -> Value {
    json!({"links": [{"id": "L1", "on": pic("p1"), "title": "Sea", "audience": "pin", "pin": "12345678", "people": [], "mode": "pinned", "release": 3, "options": {}, "created_by": by, "created_at": 5, "done": done}],
        "releases": [{"link": "L1", "number": 3, "at": 6, "by": "ann", "home": "p1", "shows": [], "about": {}, "parts": [{"id": "p1", "rev": 4, "about": {"title": "Sea"}, "data": {"words": "old"}}]}]})
}

/// Links kept elsewhere come in as they are: same id, same PIN, same release. Until the last piece is there nothing of one is shown.
#[test]
fn links_from_elsewhere_keep_their_id_pin_and_release_and_come_in_once() {
    let w = World::new();
    let ann = w.who("ann");
    assert_eq!(w.call(&ann, "sharing.import", moved(true, &ann.subject)).unwrap_err().category, Category::Denied);
    let open = |pin: &str| w.stranger("sharing.open", json!({"id": "L1", "pin": pin}));
    w.ok(&mover(), "sharing.import", moved(false, &ann.subject));
    assert_eq!(reason(open("12345678")), "NotFound", "not all of it is here");
    assert_eq!(w.ok(&mover(), "sharing.import", moved(true, &ann.subject))["imported"], 1);
    assert_eq!(open("12345678").unwrap()["part"]["data"]["words"], "old");
    assert_eq!(reason(open("12345679")), "sharing.bad_pin");
    let mut again = moved(true, &ann.subject);
    again["links"][0]["audience"] = json!("anyone");
    again["releases"][0]["parts"][0]["data"]["words"] = json!("other");
    assert_eq!(w.ok(&mover(), "sharing.import", again)["imported"], 0);
    assert_eq!(reason(open("")), "sharing.pin_required");
    assert_eq!(open("12345678").unwrap()["part"]["data"]["words"], "old");
}

// ---- wrong tries and where a PIN can be read ------------------------------------------------------------

/// The same people and pictures, on a clock the test moves, in a file and with a log that can both be read.
fn timed() -> (World, Arc<FixedClock>, std::path::PathBuf) {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("sharing-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).unwrap();
    let clock = FixedClock::at(1_700_000_000_000);
    let l: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterSqlite), Arc::new(AuthPassword), Arc::new(PolicyRoles), Arc::new(TestClock(clock.clone())), Arc::new(StdIds), Arc::new(LogFile), Arc::new(nuah_access::Access), Arc::new(Sharing::default()), Arc::new(Pics)];
    let mut p = profile(&l);
    p.settings.insert("@nuah/db-sqlite".into(), json!({"path": dir.join("it.db").to_str().unwrap()}));
    p.settings.insert("@nuah/log-file".into(), json!({"path": dir.join("it.log").to_str().unwrap(), "level": "trace"}));
    (World { core: start(l, p) }, clock, dir)
}

/// Every byte the program left behind.
fn left_behind(dir: &std::path::Path) -> Vec<u8> {
    std::fs::read_dir(dir).unwrap().flat_map(|f| std::fs::read(f.unwrap().path()).unwrap()).collect()
}
fn holds(bytes: &[u8], word: &str) -> bool {
    bytes.windows(word.len()).any(|w| w == word.as_bytes())
}

fn pinned_with(w: &World, ann: &Identity, id: &str, pin: &str) -> Value {
    w.save(ann, id, json!({"title": "Sea", "words": "waves"}));
    w.share(ann, id, json!({"audience": "pin", "pin": pin}))
}
fn try_pin(w: &World, l: &Value, pin: &str) -> Result<Value> {
    w.stranger("sharing.open", json!({"id": l["id"], "pin": pin}))
}
fn guess(w: &World, l: &Value, n: std::ops::Range<u32>) {
    for n in n {
        assert_eq!(reason(try_pin(w, l, &format!("guess-{n:04}"))), "sharing.bad_pin", "try {n}");
    }
}
fn wait_of(r: Result<Value>) -> i64 {
    let e = r.expect_err("refused");
    assert_eq!(e.reason.as_deref(), Some("sharing.too_many_tries"), "{e:?}");
    assert_eq!(e.category, Category::Denied);
    e.params["retry_after"].as_i64().unwrap()
}

#[test]
fn ten_wrong_tries_make_a_link_wait_and_whoever_was_in_stays_in() {
    let (w, clock, _) = timed();
    let ann = w.who("ann");
    let l = pinned_with(&w, &ann, "p1", "open-sesame");
    let pass = try_pin(&w, &l, "open-sesame").unwrap()["link"]["pass"].as_str().expect("a pass for whoever was right").to_string();
    assert_ne!(pass, "open-sesame");
    guess(&w, &l, 0..10);
    assert_eq!(wait_of(try_pin(&w, &l, "guess-9999")), 600);
    assert_eq!(wait_of(try_pin(&w, &l, "open-sesame")), 600, "a new reader waits, even with the right PIN");
    assert_eq!(wait_of(w.stranger("sharing.file", json!({"id": l["id"], "pin": "open-sesame", "item": pic("p1")}))), 600);
    assert_eq!(try_pin(&w, &l, &pass).unwrap()["part"]["data"]["words"], "waves", "who was in opens");
    assert_eq!(w.stranger("sharing.file", json!({"id": l["id"], "pin": pass, "item": pic("p1")})).unwrap()["data"], "AAAA");
    assert!(w.ok(&ann, "sharing.open_signed", json!({"id": l["id"]}))["part"].is_object(), "who looks after it needs no PIN");
    // refused tries are not counted, so the wait ends
    clock.advance(599_000);
    assert_eq!(wait_of(try_pin(&w, &l, "open-sesame")), 1);
    clock.advance(1_000);
    assert_eq!(try_pin(&w, &l, "open-sesame").unwrap()["part"]["data"]["words"], "waves");
}

#[test]
fn a_right_pin_counts_as_no_try_and_old_tries_are_forgotten() {
    let (w, clock, _) = timed();
    let ann = w.who("ann");
    let l = pinned_with(&w, &ann, "p1", "open-sesame");
    guess(&w, &l, 0..9);
    for _ in 0..20 {
        assert!(try_pin(&w, &l, "open-sesame").is_ok());
    }
    clock.advance(600_000);
    guess(&w, &l, 9..19);
    wait_of(try_pin(&w, &l, "open-sesame"));
}

#[test]
fn tries_on_one_link_do_not_slow_another_and_an_unknown_link_answers_as_before() {
    let (w, _, _) = timed();
    let ann = w.who("ann");
    let (a, b) = (pinned_with(&w, &ann, "p1", "open-sesame"), pinned_with(&w, &ann, "p2", "open-sesame"));
    for n in 0..30 {
        assert_eq!(reason(w.stranger("sharing.open", json!({"id": "never", "pin": format!("guess-{n:04}")}))), "NotFound");
    }
    guess(&w, &a, 0..10);
    wait_of(try_pin(&w, &a, "open-sesame"));
    assert!(try_pin(&w, &b, "open-sesame").is_ok());
    // asking with no PIN is not a try
    for _ in 0..20 {
        assert_eq!(reason(w.stranger("sharing.open", json!({"id": b["id"]}))), "sharing.pin_required");
    }
    assert!(try_pin(&w, &b, "open-sesame").is_ok());
}

#[test]
fn a_new_pin_ends_every_pass_and_starts_the_count_again() {
    let (w, _, _) = timed();
    let ann = w.who("ann");
    let l = pinned_with(&w, &ann, "p1", "open-sesame");
    let pass = try_pin(&w, &l, "open-sesame").unwrap()["link"]["pass"].as_str().unwrap().to_string();
    assert_eq!(try_pin(&w, &l, &pass).unwrap()["link"]["pass"], pass.as_str(), "the same pass, also after a restart");
    guess(&w, &l, 0..10);
    w.ok(&ann, "sharing.update", json!({"id": l["id"], "audience": "pin", "pin": "another-one"}));
    // an ended pass asks for the PIN again, and is no try: many readers coming back must not shut the link
    for _ in 0..20 {
        assert_eq!(reason(try_pin(&w, &l, &pass)), "sharing.pin_required");
    }
    assert!(try_pin(&w, &l, "another-one").is_ok());
    assert_eq!(reason(w.call(&ann, "sharing.create", json!({"on": pic("p1"), "audience": "pin", "pin": pass}))), "Invalid", "a PIN cannot look like a pass");
}

#[test]
fn a_pin_can_be_read_nowhere_after_it_was_told() {
    let (w, _, dir) = timed();
    let ann = w.who("ann");
    w.save(&ann, "p1", json!({"title": "Sea", "words": "waves"}));
    let l = w.core.call_as(&ann, "sharing.create", json!({"on": pic("p1"), "audience": "pin", "pin": "seen-nowhere-77"}), Some("k1")).unwrap().output;
    let made = w.share(&ann, "p1", json!({"audience": "pin"}))["pin"].as_str().unwrap().to_string();
    w.core.call_as(&ann, "sharing.update", json!({"id": l["id"], "audience": "pin", "pin": "fresh-nowhere-88"}), Some("k2")).unwrap();
    let mut told = vec![];
    for (op, i) in [("sharing.list", json!({"on": pic("p1")})), ("sharing.options", json!({})), ("sharing.status", json!({"id": l["id"]})), ("sharing.releases", json!({"id": l["id"]})), ("sharing.publish", json!({"id": l["id"]}))] {
        told.push(w.ok(&ann, op, i).to_string());
    }
    told.push(try_pin(&w, &l, "fresh-nowhere-88").unwrap().to_string());
    told.push(format!("{:?}", try_pin(&w, &l, "seen-nowhere-77").unwrap_err()));
    w.ok(&ann, "sharing.revoke", json!({"id": l["id"]}));
    while w.core.drain_listeners().unwrap() > 0 {}
    drop(w);
    let bytes = left_behind(&dir);
    assert!(holds(&bytes, "waves"), "the files were read");
    for pin in ["seen-nowhere-77", "fresh-nowhere-88", made.as_str()] {
        assert!(!holds(&bytes, pin), "{pin} can be read in a file");
        assert!(told.iter().all(|t| !t.contains(pin)), "{pin} was told again");
    }
}

#[test]
fn a_pin_brought_from_elsewhere_opens_and_can_be_read_nowhere() {
    let (w, _, dir) = timed();
    let ann = w.who("ann");
    let mut old = moved(true, &ann.subject);
    old["links"][0]["pin"] = json!("made-up-old-pin-42");
    w.ok(&mover(), "sharing.import", old);
    assert!(w.stranger("sharing.open", json!({"id": "L1", "pin": "made-up-old-pin-42"})).is_ok());
    drop(w);
    assert!(!holds(&left_behind(&dir), "made-up-old-pin-42"));
}

/// Seeing a picture is not sharing it, and a link to one is known only to who made it unless the keeper of the item says it belongs to the item.
#[test]
fn whoever_only_sees_an_item_can_not_share_it() {
    let w = World::new();
    let (ann, ben, cy) = (w.who("ann"), w.who("ben"), w.who("cy"));
    w.save(&ann, "p1", json!({"title": "Sea", "words": "waves", "looker": cy.subject}));
    let l = w.share(&ann, "p1", json!({}));
    let known = |p: &Identity| w.ok(p, "sharing.list", json!({"on": pic("p1")}))["links"].as_array().unwrap().iter().map(|l| l["manage"] == true).collect::<Vec<_>>();
    let create = |p: &Identity, more: Value| reason(w.call(p, "sharing.create", more));
    assert_eq!(create(&cy, json!({"on": pic("p1")})), "NotFound");
    assert_eq!(known(&cy), Vec::<bool>::new());
    // now they belong to the picture, and stand though ann may no longer share it
    w.save(&ann, "p1", json!({"keeper": ben.subject, "owner": "nobody"}));
    assert_eq!((known(&ben), known(&cy)), (vec![true], vec![false]));
    assert_eq!(w.words(&l), "waves");
    assert_eq!(create(&cy, json!({"on": pic("p1")})), "NotFound");
    // whoever keeps it may still refuse a way of sharing it to somebody who may share it
    assert_eq!(create(&ben, json!({"on": pic("p1"), "options": {"frame": "none"}})), "NotFound");
}

/// What was deleted is no right that was lost, but the place it was in may be: its maker must still see that.
#[test]
fn a_release_of_what_is_gone_stands_while_its_maker_sees_the_place_it_was_in() {
    let w = World::new();
    let ann = w.who("ann");
    let mut links = vec![];
    for (p, room) in [("p1", format!("room of {}", ann.subject)), ("p2", "room of somebody else".into())] {
        w.save(&ann, p, json!({"title": "Sea", "words": "waves"}));
        links.push(w.share(&ann, p, json!({"options": {"room": room}})));
    }
    assert!(links.iter().all(|l| w.words(l) == "waves"));
    for p in ["p1", "p2"] {
        w.ok(&ann, "pics.remove", json!({"id": p}));
    }
    assert_eq!(w.words(&links[0]), "waves");
    assert_eq!(reason(w.stranger("sharing.open", json!({"id": links[1]["id"]}))), "NotFound");
    let manage = |l: &Value| w.ok(&ann, "sharing.list", json!({"id": l["id"]}))["links"][0]["manage"].clone();
    assert_eq!((manage(&links[0]), manage(&links[1])), (json!(true), json!(false)));
}

/// While nobody can say who may do what, nothing is shown, not even a release that is already here, and the visitor learns nothing.
#[test]
fn a_link_opens_for_nobody_while_the_keeper_cannot_answer() {
    let w = World::new();
    let ann = w.who("ann");
    w.save(&ann, "p1", json!({"title": "Sea", "words": "waves"}));
    let links = [w.share(&ann, "p1", json!({"mode": "live"})), w.share(&ann, "p1", json!({"mode": "pinned"}))];
    w.save(&ann, "down", json!({}));
    for l in &links {
        for (op, more) in [("sharing.open", json!({"id": l["id"]})), ("sharing.file", json!({"id": l["id"], "item": pic("p1")}))] {
            let e = w.stranger(op, more).unwrap_err();
            assert!(e.category == Category::Internal && e.reason.is_none() && !e.params.to_string().contains("pics"), "{op}: {e:?}");
        }
    }
    w.ok(&ann, "pics.remove", json!({"id": "down"}));
    assert!(links.iter().all(|l| w.words(l) == "waves"));
}

/// A PIN link that no longer stands answers like one that never was, before it asks for its PIN: asking would tell that something is there.
#[test]
fn a_link_that_no_longer_stands_does_not_ask_for_its_pin() {
    let w = World::new();
    let ann = w.who("ann");
    w.save(&ann, "p1", json!({"title": "Sea", "words": "waves"}));
    let links = [w.share(&ann, "p1", json!({"mode": "live", "audience": "pin"})), w.share(&ann, "p1", json!({"mode": "pinned", "audience": "pin"}))];
    let asks = |l: &Value, pin: Value| [("sharing.open", json!({"id": l["id"]})), ("sharing.file", json!({"id": l["id"], "item": pic("p1")}))].map(|(op, mut i)| {
        if pin.is_string() {
            i["pin"] = pin.clone();
        }
        reason(w.stranger(op, i))
    });
    assert!(links.iter().all(|l| asks(l, Value::Null) == ["sharing.pin_required"; 2]));
    w.save(&ann, "p1", json!({"owner": "nobody"}));
    for l in &links {
        for pin in [Value::Null, json!("wrong-one"), l["pin"].clone()] {
            assert_eq!(asks(l, pin), ["NotFound"; 2]);
        }
    }
}
