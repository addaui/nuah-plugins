// SPDX-License-Identifier: Apache-2.0
//! How many runs ended, and where their time went, added up for each hour. A run is deleted after some days; what it added stays longer, and
//! says nothing of what it did. So the numbers are right however many runs there were.
use crate::{is_over, text, COUNTS, DAY, RUNS};
use nuah_kernel::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const HOUR: i64 = 3_600_000;
/// Records looked at in one step.
const STEP: usize = 200;

/// Say what kind of run it is: code sent for this once, or code that a plugin keeps.
pub(crate) fn sort(body: &mut Value) {
    let kept = body["of"]["id"].as_str().map(String::from);
    body["kind"] = json!(if kept.is_some() { "kept" } else { "run" });
    if let Some(id) = kept {
        body["kept"] = json!(id);
    }
}

/// Add a run that ended to the hour it was asked in. Called once for each run, in the change that ends it.
pub(crate) fn add(tx: &mut Tx, body: &Value) -> Result<()> {
    let hour = body["asked"].as_i64().unwrap_or(0) / HOUR * HOUR;
    let (owner, kind) = (text(body, "owner"), text(body, "kind"));
    let id: String = Sha256::digest(format!("{hour} {kind} {owner}")).iter().take(20).map(|b| format!("{b:02x}")).collect();
    let mut c = tx.get(COUNTS, &id)?.map(|d| d.body).unwrap_or_else(|| {
        json!({"owner": owner, "kind": kind, "hour": hour, "done": 0, "failed": 0, "stopped": 0, "measured": 0, "load": 0, "run": 0, "reply": 0, "memory_mb": 0})
    });
    let mut more = |k: &str, n: u64| c[k] = json!(c[k].as_u64().unwrap_or(0) + n);
    // nobody knows how an `unknown` one ended, only that it did not end well
    more(match text(body, "state") { "done" => "done", "stopped" => "stopped", _ => "failed" }, 1);
    if body["times"].is_object() {
        more("measured", 1);
        for part in ["load", "run", "reply"] {
            more(part, body["times"][part].as_u64().unwrap_or(0));
        }
    }
    c["memory_mb"] = json!(c["memory_mb"].as_u64().max(body["memory_mb"].as_u64()));
    c["until"] = json!(hour + tx.settings()["count_days"].as_i64().unwrap_or(365) * DAY);
    tx.put(COUNTS, &id, c, Expect::Any)?;
    Ok(())
}

/// The caller's own numbers, an hour a line for each kind, oldest first.
pub(crate) fn stats(tx: &Tx, days: i64) -> Result<Value> {
    let from = tx.now() - days * DAY;
    let q = Query::new().eq("owner", tx.who().subject.clone()).gte("hour", from / HOUR * HOUR).asc("hour").limit(2 * 24 * 32);
    let line = |d: Doc| {
        let mut v = d.body;
        for k in ["owner", "until"] {
            v.as_object_mut().map(|o| o.remove(k));
        }
        v
    };
    Ok(json!({"from": from, "counts": tx.query(COUNTS, &q)?.items.into_iter().map(line).collect::<Vec<_>>()}))
}

/// Runs an earlier version wrote have no kind and were not counted; counts that were kept long enough go.
pub(crate) fn settle(tx: &mut Tx) -> Result<Value> {
    let old = tx.query(RUNS, &Query::new().eq("kind", Value::Null).limit(STEP))?.items;
    let gone = tx.query(COUNTS, &Query::new().lt("until", tx.now()).limit(STEP))?.items;
    let more = old.len() == STEP || gone.len() == STEP;
    for mut d in old {
        sort(&mut d.body);
        if is_over(text(&d.body, "state")) {
            add(tx, &d.body)?;
        }
        tx.put(RUNS, &d.id, d.body, Expect::Any)?;
    }
    for d in gone {
        tx.delete(COUNTS, &d.id)?;
    }
    Ok(json!({"more": more}))
}
