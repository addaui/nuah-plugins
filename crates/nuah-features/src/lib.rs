// SPDX-License-Identifier: Apache-2.0
#![recursion_limit = "256"]
//! `@nuah/features` ([ADR 0080], moved from Madar by [ADR 0099]): the Owner switches, replaces and configures the **feature** plugins of the instance from the
//! product's settings, and never touches a **platform** plugin.
//!
//! The Face is never the authority. Every call asks the shell for the catalog, reads each plugin's class **as the Core worked it out
//! from the Manifest** (nothing in the input names a class), and refuses a platform plugin with `features.platform_plugin`. A change
//! touches one plugin's entry only: its `enabled` flag, its settings and its grants. A feature that asks for grants it does not have is
//! refused with `features.asks` and the exact list; the call that names them in `accept` is the Owner's agreement to those and no others.
//! The shell makes a plan of the change, the Owner's own call approves that plan, and it is saved only if it resolves. Where the instance
//! wants another person to approve, the plan waits for them. The code of a plugin is never added here: the catalog is fixed by the operator.
//!
//! Operations (all outbound, because they reach the shell; the plugin needs the Capability `shell`, which makes it a platform plugin
//! itself, so no Owner can switch it off from here):
//!
//!   features.list        every plugin of the catalog with its class, state and (for features) its settings form
//!   features.enable      switch a feature on, with the features it requires
//!   features.disable     switch a feature off (names what needs it; `cascade` switches those off too)
//!   features.configure   change a feature's settings
//!   features.replace     swap one provider of an extension point for another
//!   features.apply       ask the instance to start again with the saved file
//!
//! [ADR 0099]: https://docs.addaui.com/nuah/adr/0099-generic-plugins-live-in-nuah-plugins-features-and-previews-move-there-and-a-distribution-names-the-renames/
//! [ADR 0080]: https://docs.addaui.com/nuah/adr/0080-two-kinds-of-plugin-platform-plugins-are-for-the-operator-feature-plugins-are-for-the-owner-and-the-line-is-what-the-plugin-provides/

use nuah_kernel::*;
use serde_json::{json, Map, Value};
use std::sync::Arc;

pub struct Features;

fn manifest(v: Value) -> Manifest {
    serde_json::from_value(v).expect("the @nuah/features manifest")
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

fn shell(cx: &Outbound) -> Result<Arc<dyn ShellServices>> {
    cx.shell().map_err(|_| Error::reason(Category::Denied, "features.no_shell", "This instance does not let the app change its configuration (the program running it offers no shell services)"))
}

fn plugin<'a>(state: &'a Value, id: &str) -> Result<&'a Value> {
    state["plugins"].as_array().and_then(|l| l.iter().find(|p| p["id"] == id)).ok_or_else(|| Error::not_found(&format!("plugin {id}")))
}

/// The class the Core worked out; anything it did not say is platform, the safe side.
fn is_feature(p: &Value) -> bool {
    p["class"]["class"] == "feature"
}

fn must_be_feature(state: &Value, id: &str) -> Result<()> {
    if is_feature(plugin(state, id)?) {
        return Ok(());
    }
    let why = plugin(state, id)?["class"]["reasons"].as_array().map(|r| r.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("; ")).unwrap_or_default();
    Err(Error::reason(Category::Denied, "features.platform_plugin", &format!("{id} belongs to the operator ({why}). Ask the operator to change it in the console.")))
}

/// The stored Profile as the shell shows it, ready to be changed and sent back as a draft.
fn profile_of(state: &Value) -> Value {
    let mut p = state["profile"].clone();
    if !p.is_object() {
        p = json!({});
    }
    if !p["plugins"].is_object() {
        p["plugins"] = json!({});
    }
    p
}

fn entry<'a>(profile: &'a mut Value, id: &str) -> &'a mut Map<String, Value> {
    let plugins = profile["plugins"].as_object_mut().expect("plugins is an object");
    plugins.entry(id.to_string()).or_insert_with(|| json!({"enabled": false})).as_object_mut().expect("an entry is an object")
}

fn problems_error(problems: &[Problem]) -> Error {
    let text = problems.iter().map(|p| p.message.as_str()).collect::<Vec<_>>().join(" ");
    Error::reason(Category::Invalid, "features.problems", &text)
}

/// The shell's refusal, under this plugin's own name.
fn ours(mut e: Error) -> Error {
    if let Some(r) = e.reason.as_deref().and_then(|r| r.strip_prefix("change.")) {
        e.reason = Some(format!("features.{r}"));
    }
    e
}

/// Plan the change against the file it was made from, approve that plan as the person calling, and write it.
fn commit(cx: &Outbound, sh: &Arc<dyn ShellServices>, state: &Value, draft: &Value, what: &str, ids: &[&str]) -> Result<Value> {
    let plan = sh.plan(&json!({"profile": draft, "base": state["base"]}), cx.who()).map_err(ours)?;
    let problems: Vec<Problem> = serde_json::from_value(plan["problems"].clone()).map_err(|e| Error::internal(e.to_string()))?;
    if !problems.is_empty() {
        return Err(problems_error(&problems));
    }
    let id = text(&plan, "plan");
    sh.approve(id, cx.who(), "features.manage").map_err(|e| ours(e).with_params(json!({"plan": id})))?;
    let done = sh.apply(id, cx.who()).map_err(ours)?;
    cx.log(Level::Info, "features.saved", json!({"by": cx.who().subject, "what": what, "plugins": ids, "plan": id, "revision": done["revision"]}));
    Ok(json!({"saved": true, "restart_required": true}))
}

/// What a plugin asks for beside the plugins that are on in `profile`: (grant, whether it works without it).
fn asks(state: &Value, profile: &Value, id: &str) -> Result<Vec<(String, bool)>> {
    let on = |of: &Value| of.as_str().is_none_or(|o| profile["plugins"][o]["enabled"] == true);
    Ok(plugin(state, id)?["asks"].as_array().into_iter().flatten().filter(|a| on(&a["of"])).map(|a| (text(a, "grant").to_string(), a["optional"] == true)).collect())
}

/// Give the plugins that are being switched on what the Owner agreed to. A plugin keeps what it was granted before, as far as it still
/// asks for it. What it needs and was not agreed to is a refusal that lists it; what it never asked for cannot be agreed to.
fn grant(state: &Value, draft: &mut Value, ids: &[String], accept: &Value) -> Result<()> {
    let list = |v: &Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() };
    if let Some(other) = accept.as_object().into_iter().flatten().map(|(k, _)| k).find(|k| !ids.contains(k)) {
        return Err(Error::invalid("accept", &format!("{other} is not being switched on")));
    }
    let mut open = vec![];
    for id in ids {
        let asked = asks(state, draft, id)?;
        let agreed = list(&accept[id]);
        if let Some(extra) = agreed.iter().find(|g| !asked.iter().any(|(a, _)| a == *g)) {
            return Err(Error::invalid("accept", &format!("{id} does not ask for {extra}")));
        }
        let held = list(&state["profile"]["plugins"][id]["grants"]);
        let given: Vec<&String> = asked.iter().map(|(g, _)| g).filter(|g| held.contains(g) || agreed.contains(g)).collect();
        let lacking = |optional: bool| -> Vec<&String> { asked.iter().filter(|(g, o)| *o == optional && !given.contains(&g)).map(|(g, _)| g).collect() };
        if !lacking(false).is_empty() {
            open.push(json!({"id": id, "needs": lacking(false), "may": lacking(true)}));
        }
        let grants = json!(given);
        entry(draft, id).insert("grants".into(), grants);
    }
    if !open.is_empty() {
        let names = open.iter().map(|o| text(o, "id")).collect::<Vec<_>>().join(", ");
        return Err(Error::reason(Category::Conflict, "features.asks", &format!("{names} asks for permissions it does not have. Look at the list and agree to it.")).with_params(json!({"plugins": open})));
    }
    Ok(())
}

/// The point a requirement such as `editor.element@^1` names.
fn point_of(requirement: &str) -> &str {
    requirement.split('@').next().unwrap_or(requirement)
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

fn defines(p: &Value, point: &str) -> bool {
    p["defines"].as_array().into_iter().flatten().any(|d| d["name"] == point)
}

/// The plugins another one needs: those it names, and for a point it names the plugin that defines it. That is one that is on when there is
/// one, and else the only one there is; between several that are off the person chooses, so none is named.
fn needs(state: &Value, p: &Value) -> Vec<String> {
    let mut out = strs(&p["requires"]["plugins"]);
    for point in strs(&p["requires"]["extension_points"]) {
        let point = point_of(&point);
        if defines(p, point) {
            continue;
        }
        let all: Vec<&str> = state["plugins"].as_array().into_iter().flatten().filter(|o| defines(o, point)).filter_map(|o| o["id"].as_str()).collect();
        let on = all.iter().find(|id| state["profile"]["plugins"][**id]["enabled"] == true);
        if let Some(id) = on.or(if all.len() == 1 { all.first() } else { None }).filter(|id| !out.iter().any(|o| o == **id)) {
            out.push(id.to_string());
        }
    }
    out
}

/// The plugin and, when it is being switched on, the plugins it needs that are still off (all must be features: a platform plugin
/// that is off is for the operator to switch on, and the call says so).
fn with_dependencies(state: &Value, id: &str) -> Result<Vec<String>> {
    let enabled = |i: &str| state["profile"]["plugins"][i]["enabled"] == true;
    let mut out = vec![];
    let mut todo = vec![id.to_string()];
    while let Some(next) = todo.pop() {
        if out.contains(&next) {
            continue;
        }
        must_be_feature(state, &next)?;
        for dep in needs(state, plugin(state, &next)?) {
            if !enabled(&dep) {
                todo.push(dep);
            }
        }
        out.push(next);
    }
    Ok(out)
}

fn switch(cx: &Outbound, id: &str, on: bool, cascade: bool, accept: &Value) -> Result<Value> {
    let sh = shell(cx)?;
    let state = sh.state().map_err(Error::internal)?;
    must_be_feature(&state, id)?;
    let mut draft = profile_of(&state);
    let ids = if on { with_dependencies(&state, id)? } else { with_dependents(&state, id, cascade)? };
    for one in &ids {
        entry(&mut draft, one).insert("enabled".into(), json!(on));
    }
    if on {
        grant(&state, &mut draft, &ids, accept)?;
    }
    let refs: Vec<&str> = ids.iter().map(|s| s.as_str()).collect();
    let mut out = commit(cx, &sh, &state, &draft, if on { "enabled" } else { "disabled" }, &refs)?;
    out["changed"] = json!(ids);
    Ok(out)
}

/// The plugin and the enabled plugins that stop working without it: those that require it by id, those that need an extension point
/// nobody else defines, and those that need one it was the last provider of (and so on, until nothing more falls). Without `cascade` a dependent is a refusal that names them.
fn with_dependents(state: &Value, id: &str, cascade: bool) -> Result<Vec<String>> {
    let all = state["plugins"].as_array().cloned().unwrap_or_default();
    let enabled = |p: &Value| state["profile"]["plugins"][p["id"].as_str().unwrap_or("")]["enabled"] == true;
    let mut off: Vec<String> = vec![id.to_string()];
    loop {
        let mut grew = false;
        for q in all.iter().filter(|q| enabled(q)) {
            let qid = q["id"].as_str().unwrap_or("").to_string();
            if off.contains(&qid) {
                continue;
            }
            let by_id = strs(&q["requires"]["plugins"]).iter().any(|d| off.contains(d));
            let by_point = strs(&q["requires"]["extension_points"]).iter().any(|r| {
                let point = point_of(r);
                let goes = |p: &Value| p["id"].as_str().is_some_and(|i| off.iter().any(|o| o == i));
                // among the plugins that have it: some go, and none that is on stays
                let lost = |has: &dyn Fn(&Value) -> bool| all.iter().any(|p| goes(p) && has(p)) && !all.iter().any(|p| enabled(p) && !goes(p) && has(p));
                // a point that takes several providers works with none, so a plugin that names its version stays without the last one
                let one = all.iter().flat_map(|p| p["defines"].as_array().into_iter().flatten()).any(|d| d["name"] == point && d["policy"] == "single");
                lost(&|p| defines(p, point)) || ((one || point == r) && lost(&|p| strs(&p["provides"]).iter().any(|x| x == point)))
            });
            if by_id || by_point {
                off.push(qid);
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    let others: Vec<&String> = off.iter().filter(|o| *o != id).collect();
    if !others.is_empty() && !cascade {
        let names = others.iter().map(|o| o.as_str()).collect::<Vec<_>>().join(", ");
        return Err(Error::reason(Category::Conflict, "features.needed_by", &format!("{id} is needed by {names}. Switching it off switches those off too; confirm to do both.")));
    }
    for o in &off {
        must_be_feature(state, o)?;
    }
    Ok(off)
}

impl Plugin for Features {
    fn manifest(&self) -> Manifest {
        let saved = json!({"type":"object","required":["saved","restart_required"],"properties":{"saved":{"type":"boolean"},"restart_required":{"type":"boolean"},"changed":{"type":"array","items":{"type":"string"}}}});
        let accept = json!({"type":"object","additionalProperties":{"type":"array","items":{"type":"string"}},"description":"Plugin -> the grants the Owner agrees to give it, as features.asks listed them"});
        let reasons = json!({
            "features.asks": "A plugin asks for permissions it does not have; the call lists them and must name in `accept` the ones the Owner agrees to",
            "features.stale": "The configuration has changed since it was read; try again",
            "features.not_a_person": "Only a person who is signed in can change features",
            "features.same_person": "Somebody other than the one who asked has to approve it; the plan waits for them",
            "features.needs_approval": "The approval no longer counts",
            "features.platform_plugin": "This plugin belongs to the operator; change it in the console",
            "features.problems": "The change would leave the instance unable to start; nothing was saved",
            "features.needed_by": "Other features need this one; switching it off switches them off too, and the call must confirm with cascade",
            "features.no_shell": "This instance does not let the app change its configuration"
        });
        manifest(json!({
            "id": "@nuah/features", "version": "0.1.0", "name": "Features", "namespaces": ["features"],
            "description": "The Owner switches, replaces and configures the feature plugins of this instance; platform plugins stay with the operator",
            "requires": {"capabilities": ["shell"]},
            "permissions": {"features.manage": {"description": "Switch, replace and configure feature plugins", "default": ["admin", "owner"]}},
            "operations": {
                "features.list": {"kind": "outbound", "permission": "features.manage", "description": "Every plugin of the catalog with its class and state; a feature also has its settings form.",
                    "reasons": {"features.no_shell": "This instance does not let the app change its configuration"},
                    "output": {"type":"object","required":["features","platform"],"properties":{
                        "features":{"type":"array","items":{"type":"object","required":["id","kind","name","description","enabled","needs","provides"],"properties":{
                            "id":{"type":"string"},"kind":{"type":"string"},"name":{"type":"string"},"description":{"type":"string"},"version":{"type":"string"},"enabled":{"type":"boolean"},"new":{"type":"boolean"},
                            "needs":{"type":"array","items":{"type":"string"}},"provides":{"type":"array","items":{"type":"string"}},
                            "defines":{"type":"array","items":{"type":"object","required":["name","policy"],"properties":{"name":{"type":"string"},"policy":{"type":"string"}}}},
                            "asks":{"type":"array","items":{"type":"object","required":["grant","optional","held"],"properties":{"grant":{"type":"string"},"optional":{"type":"boolean"},"held":{"type":"boolean"}}}},
                            "settings_schema":{"type":["object","null"]},"settings":{"type":["object","null"]}}}},
                        "platform":{"type":"array","items":{"type":"object","required":["id","name","enabled","reasons"],"properties":{
                            "id":{"type":"string"},"name":{"type":"string"},"description":{"type":"string"},"enabled":{"type":"boolean"},"new":{"type":"boolean"},"reasons":{"type":"array","items":{"type":"string"}}}}}}}},
                "features.enable": {"kind": "outbound", "permission": "features.manage", "description": "Switch a feature plugin on. When it asks for permissions it does not have, the call is refused and lists them; it goes through when `accept` names them.",
                    "input": {"type":"object","required":["id"],"properties":{"id":{"type":"string"},"accept":accept},"additionalProperties":false}, "reasons": reasons, "output": saved},
                "features.disable": {"kind": "outbound", "permission": "features.manage", "description": "Switch a feature plugin off. When other features need it the call is refused and names them, unless it confirms with `cascade`, which switches them off too.",
                    "input": {"type":"object","required":["id"],"properties":{"id":{"type":"string"},"cascade":{"type":"boolean"}},"additionalProperties":false}, "reasons": reasons, "output": saved},
                "features.configure": {"kind": "outbound", "permission": "features.manage", "description": "Change the settings of a feature plugin.", "reasons": reasons, "output": saved,
                    "input": {"type":"object","required":["id","settings"],"properties":{"id":{"type":"string"},"settings":{"type":"object"}},"additionalProperties":false}},
                "features.replace": {"kind": "outbound", "permission": "features.manage", "description": "Swap one provider of an extension point for another, both feature plugins.", "reasons": reasons, "output": saved,
                    "input": {"type":"object","required":["from","to"],"properties":{"from":{"type":"string"},"to":{"type":"string"},"accept":accept},"additionalProperties":false}},
                "features.apply": {"kind": "outbound", "permission": "features.manage", "description": "Start the instance again with the saved file, so the changes show.", "reasons": reasons,
                    "output": {"type":"object","required":["restarting"],"properties":{"restarting":{"type":"boolean"}}}}
            }
        }))
    }

    fn bind(&self, b: &mut Bindings) {
        b.outbound("features.list", |cx, _| {
            let state = shell(cx)?.state().map_err(Error::internal)?;
            let enabled = |id: &str| state["profile"]["plugins"][id]["enabled"] == true;
            // a plugin the saved file has never named came with a newer version of the product: the Owner is told, and decides
            let is_new = |id: &str| state["profile"]["plugins"][id].is_null();
            let (mut features, mut platform) = (vec![], vec![]);
            for p in state["plugins"].as_array().cloned().unwrap_or_default() {
                let id = p["id"].as_str().unwrap_or("");
                if is_feature(&p) {
                    let held = &state["profile"]["plugins"][id]["grants"];
                    let asks: Vec<Value> = asks(&state, &state["profile"], id)?.into_iter().map(|(g, o)| json!({"held": held.as_array().is_some_and(|h| h.contains(&json!(g))), "grant": g, "optional": o})).collect();
                    features.push(json!({
                        "id": id, "kind": p["kind"], "name": p["name"], "description": p["description"], "version": p["version"], "enabled": enabled(id), "new": is_new(id),
                        "needs": needs(&state, &p), "provides": p["provides"], "defines": p["defines"], "asks": asks,
                        "settings_schema": p["settings_schema"], "settings": state["profile"]["plugins"][id]["settings"]
                    }));
                } else {
                    platform.push(json!({"id": id, "name": p["name"], "description": p["description"], "enabled": enabled(id), "new": is_new(id), "reasons": p["class"]["reasons"]}));
                }
            }
            Ok(json!({"features": features, "platform": platform}))
        });
        b.outbound("features.enable", |cx, i| switch(cx, text(&i, "id"), true, false, &i["accept"]));
        b.outbound("features.disable", |cx, i| switch(cx, text(&i, "id"), false, i["cascade"] == true, &Value::Null));
        b.outbound("features.configure", |cx, i| {
            let (sh, id) = (shell(cx)?, text(&i, "id"));
            let state = sh.state().map_err(Error::internal)?;
            must_be_feature(&state, id)?;
            let mut draft = profile_of(&state);
            entry(&mut draft, id).insert("settings".into(), i["settings"].clone());
            commit(cx, &sh, &state, &draft, "configured", &[id])
        });
        b.outbound("features.replace", |cx, i| {
            let (sh, from, to) = (shell(cx)?, text(&i, "from"), text(&i, "to"));
            let state = sh.state().map_err(Error::internal)?;
            must_be_feature(&state, from)?;
            must_be_feature(&state, to)?;
            let points = |id: &str| -> Vec<String> { plugin(&state, id).ok().and_then(|p| p["provides"].as_array().cloned()).unwrap_or_default().iter().filter_map(|x| x.as_str().map(String::from)).collect() };
            // Only a point that takes one provider can be swapped; several providers of a shared point are all on together.
            let single: Vec<String> = state["plugins"].as_array().cloned().unwrap_or_default().iter().flat_map(|p| p["defines"].as_array().cloned().unwrap_or_default()).filter(|d| d["policy"] == "single").filter_map(|d| d["name"].as_str().map(String::from)).collect();
            if !points(from).iter().any(|p| single.contains(p) && points(to).contains(p)) {
                return Err(Error::invalid("to", &format!("{to} does not provide a point that takes one provider and that {from} provides, so it cannot replace it")));
            }
            let mut draft = profile_of(&state);
            entry(&mut draft, from).insert("enabled".into(), json!(false));
            entry(&mut draft, to).insert("enabled".into(), json!(true));
            grant(&state, &mut draft, &[to.to_string()], &i["accept"])?;
            commit(cx, &sh, &state, &draft, "replaced", &[from, to])
        });
        b.outbound("features.apply", |cx, _| {
            let sh = shell(cx)?;
            cx.log(Level::Warn, "features.apply", json!({"by": cx.who().subject}));
            sh.restart();
            Ok(json!({"restarting": true}))
        });
    }
}
