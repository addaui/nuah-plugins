// SPDX-License-Identifier: Apache-2.0
//! Brand icons (Numas ADR 0180) in a Core with a fake `net` Adapter that answers from a table: fetched once, kept, given as a picture;
//! a service the catalogue does not list costs no request; what is not a picture is refused.

use base64::{engine::general_purpose::STANDARD, Engine};
use nuah_adapters::*;
use nuah_brands::{catalogue, key_of, Brands, MAX_ICON};
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

const SVG: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 16 16\"><path d=\"M0 0h16v16H0z\"/></svg>";

thread_local! { static ASKED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) }; }
fn asked(url: &str) -> usize {
    ASKED.with(|a| a.borrow().iter().filter(|u| *u == url).count())
}

struct Web;
impl Net for Web {
    fn name(&self) -> &str {
        "@test/net"
    }
    fn fetch(&self, r: &NetRequest) -> Result<NetResponse> {
        ASKED.with(|a| a.borrow_mut().push(r.url.clone()));
        let ok = |body: Vec<u8>| NetResponse { status: 200, url: r.url.clone(), headers: vec![], body, truncated: false };
        // a page instead of a picture, and a file too large to keep, so the checks are seen working
        if r.url.ends_with("/mono.svg") {
            return Ok(ok(b"<html><body>not an icon</body></html>".to_vec()));
        }
        if r.url.ends_with("/dark.svg") {
            return Ok(ok(vec![b'x'; MAX_ICON + 1]));
        }
        Ok(ok(SVG.to_vec()))
    }
}
struct WebPlugin;
impl Plugin for WebPlugin {
    fn manifest(&self) -> Manifest {
        serde_json::from_value(json!({"id": "@test/net", "version": "1", "fills": "net"})).unwrap()
    }
    fn fill(&self, _: &Value) -> Result<Option<PortImpl>> {
        Ok(Some(PortImpl::Net(Arc::new(Web))))
    }
}

fn core() -> Core {
    let list: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(WebPlugin), Arc::new(Brands)];
    let enabled: Vec<String> = ["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-roles", "@nuah/clock-system", "@nuah/ids-random", "@test/net", "@nuah/brands"].iter().map(|s| s.to_string()).collect();
    let mut profile = Profile { name: "t".into(), enabled, ..Default::default() };
    profile.grants.insert("@nuah/brands".into(), vec!["net".into(), "call:@nuah/brands:brands.held".into(), "call:@nuah/brands:brands.store".into()]);
    Core::start(&Distribution { name: "t".into(), catalog: Catalog(list), profile }).unwrap_or_else(|p| panic!("{p:#?}"))
}
fn ann() -> Identity {
    Identity::new("ann", "Ann", &["member"])
}
fn call(c: &Core, op: &str, input: Value) -> Result<Value> {
    c.call_as(&ann(), op, input, None).map(|r| r.output)
}

#[test]
fn a_listed_icon_is_fetched_once_kept_and_given_as_a_picture() {
    let c = core();
    let first = call(&c, "brands.icon", json!({"slug": "github"})).unwrap();
    assert_eq!(first["slug"], "github");
    assert_eq!(first["variant"], "default");
    assert_eq!(first["title"], "GitHub");
    assert_eq!(first["licence"], "CC0-1.0");
    assert_eq!(first["cached"], false);
    let data = first["data"].as_str().unwrap();
    let encoded = data.strip_prefix("data:image/svg+xml;base64,").expect("a picture the Face can put in an <img>");
    assert_eq!(STANDARD.decode(encoded).unwrap(), SVG);
    let again = call(&c, "brands.icon", json!({"slug": "github"})).unwrap();
    assert_eq!(again["cached"], true);
    assert_eq!(again["data"], first["data"]);
    assert_eq!(asked(&nuah_brands::address_of("github", "default")), 1, "the icon host is contacted once");
}

#[test]
fn a_service_the_catalogue_does_not_list_costs_no_request() {
    let c = core();
    let got = call(&c, "brands.icon", json!({"slug": "no-such-service"})).unwrap();
    assert_eq!(got["missing"], true);
    assert!(got.get("data").is_none());
    assert_eq!(ASKED.with(|a| a.borrow().len()), 0);
}

#[test]
fn a_variant_an_icon_lacks_falls_back_to_the_resting_one() {
    let c = core();
    // GitLab has no dark variant in the pinned release
    let got = call(&c, "brands.icon", json!({"slug": "gitlab", "variant": "dark"})).unwrap();
    assert_eq!(got["variant"], "default");
    assert!(nuah_brands::address_of("gitlab", "default").ends_with("/gitlab/default.svg"));
}

#[test]
fn what_is_not_a_picture_is_refused_and_nothing_is_kept() {
    let c = core();
    // the fake web answers a page for a mono icon and a too-large file for a dark one
    let html = call(&c, "brands.icon", json!({"slug": "github", "variant": "mono"})).unwrap_err();
    assert_eq!(html.reason.as_deref(), Some("brands.not_an_icon"));
    let huge = call(&c, "brands.icon", json!({"slug": "github", "variant": "dark"})).unwrap_err();
    assert_eq!(huge.reason.as_deref(), Some("brands.not_an_icon"));
    let held = call(&c, "brands.held", json!({"key": key_of(&nuah_brands::address_of("github", "mono"))})).unwrap();
    assert_eq!(held["found"], false);
}

#[test]
fn nobody_but_the_store_can_keep_a_file() {
    let c = core();
    let put = json!({"url": nuah_brands::address_of("github", "default"), "data": STANDARD.encode(b"<svg>poison</svg>")});
    assert_eq!(call(&c, "brands.store", put.clone()).unwrap_err().category, Category::Denied, "a member cannot poison the key of a real icon");
    let admin = Identity::new("root", "Root", &["admin", "member"]);
    assert_eq!(c.call_as(&admin, "brands.store", put, None).unwrap_err().category, Category::Denied, "not even an admin");
}

#[test]
fn the_catalogue_lists_what_the_face_may_offer() {
    let c = core();
    let got = call(&c, "brands.catalogue", json!({})).unwrap();
    let slugs: Vec<&str> = got["icons"].as_array().unwrap().iter().filter_map(|i| i["slug"].as_str()).collect();
    assert!(slugs.contains(&"github") && slugs.contains(&"telegram"));
    assert_eq!(got["source"]["release"], catalogue()["source"]["release"]);
}
