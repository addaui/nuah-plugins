// SPDX-License-Identifier: Apache-2.0
//! Pictures from a service in the common format: what is sent, and which answers are trusted.
mod common;
use common::*;
use nuah_adapters::NetPublic;
use nuah_kernel::*;
use nuah_pictures::{Pictures, PicturesVendor};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const MAKE: &str = "https://vendor.test/v1/images/generations";

fn answers(web: &Web, data: Value) {
    web.put(MAKE, 200, serde_json::to_vec(&json!({"data": data, "usage": {"cost": 0.2}})).unwrap());
}
fn make(w: &World) -> Result<Value> {
    w.call("ada", "pictures.make", json!({"prompt": "a boat"}))
}

/// A real server on this machine, asked over a real connection.
#[test]
fn a_picture_is_made_and_edited_at_a_service_on_this_machine() {
    let s = serve("200 OK", json!({"data": [{"b64_json": b64(&png(7))}]}));
    let w = World::of(vec![Arc::new(NetPublic { allow_private: true }), Arc::new(Pictures), Arc::new(PicturesVendor { allow_http: true })], &[("@nuah/pictures-vendor", vendor_settings(&s.address))]);
    let made = w.ok("ada", "pictures.make", json!({"prompt": "a boat", "size": "1024x1024", "count": 1}));
    assert_eq!((&made["pictures"], &made["model"]), (&json!([picture(7)]), &json!("vendor/draw-1")));
    w.ok("ada", "pictures.make", json!({"prompt": "at \"sea\"\r\n--x", "from": made["pictures"]}));
    let got = s.got.lock().unwrap();
    assert!(got[0].0.starts_with("POST /v1/images/generations ") && got[0].0.to_lowercase().contains("authorization: bearer a-pretend-key"));
    assert_eq!(serde_json::from_slice::<Value>(&got[0].1).unwrap(), json!({"model": "draw-1", "prompt": "a boat", "size": "1024x1024", "n": 1}));
    assert!(got[1].0.starts_with("POST /v1/images/edits ") && got[1].0.contains("multipart/form-data; boundary="));
    assert!(got[1].1.windows(13).any(|x| x == png(7)), "the picture itself goes along");
}

#[test]
fn a_link_is_followed_only_to_the_service_itself() {
    let web = Web::default();
    let w = World::vendor(&web, vec![]);
    web.put("https://vendor.test/p/1", 200, png(1));
    answers(&web, json!([{"url": "https://vendor.test/p/1"}]));
    let r = make(&w).unwrap();
    assert_eq!((&r["pictures"], &r["cost"]), (&json!([picture(1)]), &json!({"amount": 0.2, "currency": "USD"})));
    let link = web.seen.lock().unwrap()[1].clone();
    assert!(!link.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("authorization")), "the key goes to the service, not after a link");
    for bad in ["https://elsewhere.test/p/1", "http://vendor.test/p/1", "https://vendor.test:8443/p/1", "https://vendor.test@evil.test/p", "https://10.0.0.5/p", "file:///etc/passwd", "https://vendor.test.evil.test/p"] {
        web.put(bad, 200, png(9));
        answers(&web, json!([{"url": bad}]));
        let e = make(&w).unwrap_err();
        assert_eq!((e.reason.as_deref(), &e.params["charged"]), (Some("pictures-vendor.other_host"), &json!(true)), "{bad}");
        assert!(!web.urls().contains(&bad.to_string()), "{bad} was not even asked");
    }
    web.moved("https://vendor.test/p/2", "https://elsewhere.test/p/2", 200, png(2));
    answers(&web, json!([{"url": "https://vendor.test/p/2"}]));
    assert_eq!(why(make(&w)), "pictures-vendor.other_host", "nor by way of a redirect");
}

#[test]
fn a_second_host_is_used_when_the_administrator_names_it_but_never_a_private_one() {
    let web = Web::default();
    let mut s = vendor_settings("https://vendor.test/v1");
    s["picture_hosts"] = json!(["store.test", "10.0.0.5"]);
    let w = World::of(vec![Arc::new(web.clone()), Arc::new(Pictures), Arc::new(PicturesVendor::default())], &[("@nuah/pictures-vendor", s)]);
    web.put("https://store.test/1", 200, png(3));
    answers(&web, json!([{"url": "https://store.test/1"}]));
    assert_eq!(make(&w).unwrap()["pictures"], json!([picture(3)]));
    answers(&web, json!([{"url": "https://10.0.0.5/1"}]));
    assert_eq!(why(make(&w)), "pictures-vendor.not_fetched");
}

#[test]
fn too_large_and_not_a_picture_are_refused_and_the_good_one_stays() {
    let web = Web::default();
    let w = World::vendor(&web, vec![]);
    let mut big = png(0);
    big.resize(25 * 1024 * 1024 + 1, 0);
    web.put("https://vendor.test/big", 200, big);
    web.put("https://vendor.test/page", 200, b"<html>sign in</html>".to_vec());
    web.put("https://vendor.test/ok", 200, png(4));
    answers(&web, json!([{"url": "https://vendor.test/big"}]));
    assert_eq!(why(make(&w)), "pictures.too_big");
    answers(&web, json!([{"url": "https://vendor.test/page"}]));
    assert_eq!(why(make(&w)), "pictures.not_a_picture");
    answers(&web, json!([{"url": "https://vendor.test/big"}, {"url": "https://vendor.test/ok"}, {}]));
    let r = make(&w).unwrap();
    assert_eq!((r["pictures"].as_array().unwrap().len(), r["left_out"].as_array().unwrap().len()), (1, 2));
}

#[test]
fn what_the_service_says_tells_whether_it_may_have_been_paid() {
    let web = Web::default();
    let w = World::vendor(&web, vec![]);
    let e = make(&w).unwrap_err();
    assert_eq!((e.reason.as_deref(), &e.params["charged"]), (Some("pictures-vendor.unknown"), &json!("unknown")), "no answer says nothing about the bill");
    for (status, reason, charged) in [(401, "key_refused", json!(false)), (429, "refused", json!(false)), (400, "refused", json!(false)), (408, "unknown", json!("unknown")), (502, "unknown", json!("unknown"))] {
        web.put(MAKE, status, b"a-pretend-key".to_vec());
        let e = make(&w).unwrap_err();
        assert_eq!((e.reason.as_deref(), &e.params["charged"]), (Some(format!("pictures-vendor.{reason}").as_str()), &charged), "{status}");
        assert!(!format!("{e:?}").contains("a-pretend-key"), "nothing the service says is passed on");
    }
    web.put(MAKE, 200, b"not json".to_vec());
    assert_eq!(make(&w).unwrap_err().params["charged"], json!(true));
    answers(&web, json!([]));
    assert_eq!(why(make(&w)), "pictures.nothing_came");
}

/// The key is the administrator's, so nobody spends it past the budget by asking the maker itself.
#[test]
fn a_person_cannot_go_round_the_budget_to_the_maker() {
    let web = Web::default();
    let w = World::vendor(&web, vec![Arc::new(Budgets(Arc::new(Mutex::new(Some(false)))))]);
    assert_eq!(why(make(&w)), "pictures.over_budget");
    for n in ["member", "admin"] {
        let e = w.core.call_as(&Identity::new("ada", "ada", &[n]), "pictures-vendor.make", json!({"model": "draw-1", "prompt": "x"}), None).map(|_| ()).unwrap_err();
        assert_eq!(e.category, Category::Denied);
    }
    assert!(web.urls().is_empty());
}

#[test]
fn it_waits_to_be_set_up_and_refuses_an_open_address() {
    let web = Web::default();
    let plugins = || -> Vec<Arc<dyn Plugin>> { vec![Arc::new(web.clone()), Arc::new(Pictures), Arc::new(PicturesVendor::default())] };
    let w = World::of(plugins(), &[]);
    assert_eq!(w.ok("ada", "pictures.models", json!({}))["models"], json!([]));
    let w = World::of(plugins(), &[("@nuah/pictures-vendor", vendor_settings("http://vendor.test/v1"))]);
    assert_eq!(w.ok("ada", "pictures.models", json!({}))["models"], json!([]), "a key never travels in the open");
    assert!(web.urls().is_empty());
}

#[test]
fn its_settings_are_ones_an_administrator_can_be_shown() {
    let s = PicturesVendor::default().manifest().settings_schema;
    assert!(nuah_kernel::setup::settings_annotation_problems(&s).is_empty());
    assert!(!nuah_kernel::setup::redact(&vendor_settings("https://vendor.test"), &s).to_string().contains("a-pretend-key"));
}

/// The platform hands over at most 64 MB, and stops an answer that is larger after it was paid for.
#[test]
fn more_than_can_be_handed_over_is_left_out_not_lost_altogether() {
    let web = Web::default();
    let w = World::vendor(&web, vec![]);
    let mut large = png(1);
    large.resize(20 * 1024 * 1024, 0);
    let links: Vec<Value> = (0..4).map(|n| format!("https://vendor.test/p/{n}")).map(|u| { web.put(&u, 200, large.clone()); json!({"url": u}) }).collect();
    answers(&web, json!(links));
    let r = make(&w).unwrap();
    assert_eq!((r["pictures"].as_array().unwrap().len(), r["left_out"].as_array().unwrap().len()), (2, 2));
    assert_eq!(r["left_out"][0]["reason"], "pictures.too_big");
}

#[test]
fn what_the_administrators_key_spends_counts_as_shared() {
    let (web, u) = (Web::default(), Usage::default());
    let w = World::vendor(&web, vec![Arc::new(u.clone())]);
    answers(&web, json!([{"b64_json": b64(&png(1))}]));
    make(&w).unwrap();
    web.put(MAKE, 502, vec![]);
    make(&w).unwrap_err();
    let kept = u.0.lock().unwrap().clone();
    assert_eq!((&kept[0]["shared"], &kept[1]["shared"], &kept[1]["ok"], &kept[0]["by"]), (&json!(true), &json!(true), &json!(false), &json!("ada")));
}

#[test]
fn their_class_is_told_by_what_they_ask_for() {
    use nuah_pictures::PictureStudio;
    let class = |p: &dyn Plugin| p.manifest().class().class;
    assert_eq!(class(&PicturesVendor::default()), PluginClass::Platform);
    assert_eq!((class(&Pictures), class(&PictureStudio)), (PluginClass::Feature, PluginClass::Feature));
}

#[test]
fn options_and_a_mask_go_to_the_service_under_its_own_names() {
    let s = serve("200 OK", json!({"data": [{"b64_json": b64(&png(7))}]}));
    let mut set = vendor_settings(&s.address);
    set["models"][0]["mask"] = json!(true);
    set["models"][0]["options"] = json!({"shape": {"values": ["16:9"]}, "format": {"values": ["webp"]}, "compression": {"min": 0, "max": 100}});
    let w = World::of(vec![Arc::new(NetPublic { allow_private: true }), Arc::new(Pictures), Arc::new(PicturesVendor { allow_http: true })], &[("@nuah/pictures-vendor", set)]);
    let options = json!({"shape": "16:9", "format": "webp", "compression": 80});
    w.ok("ada", "pictures.make", json!({"prompt": "a boat", "options": options}));
    w.ok("ada", "pictures.make", json!({"prompt": "a boat", "options": options, "from": [picture(1)], "mask": picture(2)}));
    let got = s.got.lock().unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&got[0].1).unwrap(), json!({"model": "draw-1", "prompt": "a boat", "n": 1, "aspect_ratio": "16:9", "output_format": "webp", "output_compression": 80}));
    let form = String::from_utf8_lossy(&got[1].1).to_string();
    for part in ["name=\"aspect_ratio\"\r\n\r\n16:9\r\n", "name=\"output_compression\"\r\n\r\n80\r\n", "name=\"image[]\"; filename=\"0.png\"", "name=\"mask\"; filename=\"1.png\""] {
        assert!(form.contains(part), "{part}");
    }
}

/// Whoever may change the address may not read the key, and does not get it sent to himself either.
#[test]
fn the_key_goes_only_to_the_host_it_was_given_for() {
    let web = Web::default();
    let with = |address: &str, key: &str| {
        let mut s = vendor_settings("https://vendor.test/v1");
        (s["address"], s["key"]) = (json!(address), json!(key));
        World::of(vec![Arc::new(web.clone()), Arc::new(Pictures), Arc::new(PicturesVendor::default())], &[("@nuah/pictures-vendor", s)])
    };
    let ask = |w: &World| w.core.call_as(&Identity::new("@nuah/pictures", "p", &["plugin:@nuah/pictures"]), "pictures-vendor.make", json!({"model": "draw-1", "prompt": "x"}), None).map(|r| r.output);
    let good = "vendor.test a-pretend-key";
    for (address, key) in [
        ("https://elsewhere.test/v1", good),
        ("https://vendor.test:8443/v1", good),
        ("https://vendor.test.evil.test/v1", good),
        ("https://vendor.test/v1", "a-pretend-key"),
        ("https://vendor.test/v1", "you@vendor.test a-pretend-key"),
    ] {
        let w = with(address, key);
        assert_eq!(w.ok("ada", "pictures.models", json!({}))["models"], json!([]), "{address}: nothing can be made there");
        let e = ask(&w).unwrap_err();
        assert_eq!((e.reason.as_deref(), &e.params["charged"]), (Some("pictures-vendor.key_elsewhere"), &json!(false)), "{address}");
        assert!(!format!("{e:?}").contains("a-pretend-key"));
    }
    assert!(web.urls().is_empty(), "nobody was asked, with the key or without it");
    answers(&web, json!([{"b64_json": b64(&png(1))}]));
    ask(&with("https://VENDOR.test:443/v1", " vendor.test   a-pretend-key ")).unwrap();
    let sent = web.seen.lock().unwrap()[0].clone();
    assert!(sent.headers.iter().any(|(k, v)| k.eq_ignore_ascii_case("authorization") && v == "Bearer a-pretend-key"), "the host is not a part of it");
    assert!(!sent.follow);
    // a service on the own network may need no key
    let _ = ask(&with("https://elsewhere.test/v1", ""));
    assert!(web.seen.lock().unwrap()[1].headers.iter().all(|(k, _)| !k.eq_ignore_ascii_case("authorization")));
}
