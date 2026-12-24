// SPDX-License-Identifier: Apache-2.0
//! A real fetch from the pinned release through the public-address guard, not part of `cargo test`:
//! `cargo test -p nuah-brands --test live -- --ignored`. It contacts GitHub once and keeps nothing outside the test's own Core.

use nuah_adapters::*;
use nuah_brands::{address_of, Brands};
use nuah_kernel::*;
use serde_json::{json, Value};
use std::sync::Arc;

fn core() -> Core {
    let list: Vec<Arc<dyn Plugin>> = vec![Arc::new(AdapterMemory), Arc::new(AuthLocal), Arc::new(PolicyRoles), Arc::new(StdClock), Arc::new(StdIds), Arc::new(NetPublic::default()), Arc::new(Brands)];
    let enabled: Vec<String> = ["@nuah/db-memory", "@nuah/auth-local", "@nuah/policy-roles", "@nuah/clock-system", "@nuah/ids-random", "@nuah/net-public", "@nuah/brands"].iter().map(|s| s.to_string()).collect();
    let mut profile = Profile { name: "live".into(), enabled, ..Default::default() };
    profile.grants.insert("@nuah/brands".into(), vec!["net".into(), "call:@nuah/brands:brands.held".into(), "call:@nuah/brands:brands.store".into()]);
    Core::start(&Distribution { name: "live".into(), catalog: Catalog(list), profile }).unwrap_or_else(|p| panic!("{p:#?}"))
}

#[test]
#[ignore = "contacts the pinned thesvg release once; run it by hand when moving to a new release"]
fn the_pinned_release_serves_a_usable_icon() {
    let c = core();
    let ann = Identity::new("ann", "Ann", &["member"]);
    let got: Value = c.call_as(&ann, "brands.icon", json!({"slug": "github"}), None).unwrap().output;
    assert_eq!(got["slug"], "github");
    assert_eq!(got["title"], "GitHub");
    assert_eq!(got["licence"], "CC0-1.0");
    let data = got["data"].as_str().unwrap();
    assert!(data.starts_with("data:image/svg+xml;base64,"), "{}", &data[..data.len().min(80)]);
    assert!(address_of("github", "default").ends_with("/public/icons/github/default.svg"));
    // the second answer comes from the store, without asking again
    let again: Value = c.call_as(&ann, "brands.icon", json!({"slug": "github"}), None).unwrap().output;
    assert_eq!(again["cached"], true);
    assert_eq!(again["data"], got["data"]);
}
