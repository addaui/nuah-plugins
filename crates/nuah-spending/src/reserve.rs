// SPDX-License-Identifier: Apache-2.0
//! Keeping money aside before paid work and saying afterwards what it cost. [`crate::ask`] only looks, so two calls at the same moment can
//! both pass a limit; here they cannot.
//!
//! ```text
//! "imports": nuah_spending::imports()                               // in the manifest: the aliases `usage` and `budgets`
//!
//! let spend = Spend { source: "pictures", what: "picture", times: 1, item: Some(("aiaccounts.account", id)), most: Most::Unknown };
//! let kept = match nuah_spending::reserve(cx, spend) {
//!     Ok(kept) => kept,
//!     Err(Stopped::Refused { reason, .. }) => return Err(/* the plugin's own "over budget", with `reason` */),
//!     Err(Stopped::Unknown) => return Err(nuah_spending::unknown("pictures")),
//! };
//! match service.make() {
//!     Ok(a) => kept.spent(cx, Used { units: json!({"pictures": 1}), cost: a.cost, ok: true, shared }),
//!     Err(e) if e.never_sent => kept.nothing_spent(cx),
//!     Err(_) => kept.spent(cx, Used { units: json!({}), cost: None, ok: false, shared }),   // a timeout, or an answer cut short, may have been paid for
//! }
//! ```
//!
//! Do not call `usage.record` as well: `spent` writes the use down, with limits or without them.

use crate::{import, ALIAS};
use nuah_kernel::telemetry::Level;
use nuah_kernel::*;
use serde_json::{json, Value};

const USAGE: &str = "usage";

/// The imports for the manifest of a plugin that reserves. One range for everybody who spends, as with [`import`].
pub fn imports() -> Value {
    let mut budgets = import();
    budgets["operations"] = json!(["budgets.check", "budgets.reserve", "budgets.settle"]);
    json!({USAGE: {"plugin": "@nuah/usage", "version": ">=0.1.0, <2.0.0", "operations": ["usage.record"], "optional": true}, ALIAS: budgets})
}

/// The most the work can cost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Most<'a> {
    /// Nobody told this plugin. The price an administrator gave counts; without one, a limit that stops says no.
    Unknown,
    /// The service itself says that it costs nothing. Never for a price that is only missing. No limit is asked, so limits that cannot
    /// answer do not stop it.
    Free { currency: &'a str },
    /// An amount of zero, or one that is no number, is taken for [`Most::Unknown`].
    UpTo { amount: f64, currency: &'a str },
}

#[derive(Debug, Clone, Copy)]
pub struct Spend<'a> {
    /// The namespace that spends.
    pub source: &'a str,
    /// The kind of use, such as `picture` or the name of a model. A limit can be for one kind.
    pub what: &'a str,
    /// How many of `what`. The price an administrator gave is for one; [`Most::UpTo`] is for all of them.
    pub times: u32,
    /// What it is spent on or with, such as a connection, as (type, id). A limit can be for one item.
    pub item: Option<(&'a str, &'a str)>,
    pub most: Most<'a>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stopped {
    /// `reason` are words for the person, `why` is a code: `used_up`, `not_enough`, `no_price` or `unwritten`.
    Refused { reason: Value, why: Value },
    /// The limits are switched on and cannot say. Refuse with [`crate::unknown`].
    Unknown,
}

/// What the work came to.
#[derive(Debug, Clone)]
pub struct Used {
    /// Counts by name, `{"pages": 3}`. Those the service did not tell are left out.
    pub units: Value,
    /// `{amount, currency}` as the service told it. None when it did not: then what was kept aside counts. Never zero for unknown.
    pub cost: Option<Value>,
    pub ok: bool,
    /// Paid for together, so who looks after costs sees it.
    pub shared: bool,
}

/// Money kept aside. Dropped without a word, as in a crash, it counts as spent in its day and month, until an administrator gives it back.
#[must_use = "say how the work ended, with `spent` or `nothing_spent`"]
#[derive(Debug)]
pub struct Reserved {
    /// None when there are no limits, or it is free.
    id: Option<String>,
    /// The use as Usage wants it, for when there are no limits and it is written there directly.
    entry: Value,
    most: Option<Value>,
}

/// Keep money aside before anything is sent. Without limits installed, or with them switched off, that is always possible.
/// After this, every way out of the work says how it ended.
pub fn reserve(cx: &Outbound, s: Spend) -> std::result::Result<Reserved, Stopped> {
    reserve_for(cx, s, None)
}

/// The same, with a closer name within `what`, such as the model a picture is made with. It is shown in Usage, and an administrator can give
/// it a price of its own; limits are for `what`.
pub fn reserve_for(cx: &Outbound, s: Spend, detail: Option<&str>) -> std::result::Result<Reserved, Stopped> {
    let most = match s.most {
        Most::Free { currency } => Some(json!({"amount": 0, "currency": currency})),
        Most::UpTo { amount, currency } if amount.is_finite() && amount > 0.0 => Some(json!({"amount": amount, "currency": currency})),
        _ => None,
    };
    let mut entry = json!({"source": s.source, "what": s.what});
    if let Some((kind, id)) = s.item {
        entry["item"] = json!({"type": kind, "id": id});
    }
    if let Some(d) = detail {
        entry["detail"] = json!(d);
    }
    if let Most::Free { .. } = s.most {
        return Ok(Reserved { id: None, entry, most });
    }
    if let Partner::Absent = cx.partner(ALIAS) {
        return Ok(Reserved { id: None, entry, most });
    }
    let mut question = entry.clone();
    if s.times > 1 {
        question["count"] = json!(s.times);
    }
    if let Some(m) = &most {
        question["cost"] = m.clone();
    }
    let id = keep(cx, s.source, question)?;
    Ok(Reserved { id, entry, most })
}

/// Ask for the money, once the limits are known to be there.
fn keep(cx: &Outbound, source: &str, question: Value) -> std::result::Result<Option<String>, Stopped> {
    let unsure = |why: Value| {
        cx.log(Level::Error, &format!("{source}.budget_unknown"), why);
        Err(Stopped::Unknown)
    };
    if let Partner::Unfit(u) = cx.partner(ALIAS) {
        return unsure(json!({"why": u.why, "message": u.message}));
    }
    // as this plugin: a person may not keep money aside, or anybody could use up what is there for everybody
    match cx.call_as_self("budgets.reserve", question) {
        Ok(a) if a["allowed"] == true && a["id"].is_string() => Ok(a["id"].as_str().map(String::from)),
        Ok(a) if a["allowed"] == false => Err(Stopped::Refused { reason: a["reason"].clone(), why: a["why"].clone() }),
        Ok(_) => unsure(json!({"why": "no_clear_answer"})),
        Err(e) => unsure(json!({"why": "failed", "category": e.category, "reason": e.reason})),
    }
}

impl Reserved {
    /// The id of the reservation, for a paid call another plugin makes for this one (`hold` of `aiaccounts.call`). None when no limits are
    /// installed. What is free was not reserved yet, so that is done now, for nothing. Ask it before the work and settle as always.
    pub fn hold(&mut self, cx: &Outbound) -> std::result::Result<Option<&str>, Stopped> {
        if self.id.is_none() && !matches!(cx.partner(ALIAS), Partner::Absent) {
            let mut question = self.entry.clone();
            question["cost"] = self.most.clone().unwrap_or(Value::Null);
            self.id = keep(cx, self.entry["source"].as_str().unwrap_or("spending"), question)?;
        }
        Ok(self.id.as_deref())
    }

    /// Nothing was sent, or the service clearly said that it costs nothing.
    pub fn nothing_spent(self, cx: &Outbound) {
        if let Some(id) = &self.id {
            self.settle(cx, json!({"id": id}));
        }
    }

    /// The work was done, or may have been: write it down and give back the rest. The answer is the id of the entry
    /// in Usage: when the service tells the cost later, call `usage.correct` with it, as the plugin itself. None when it is not written
    /// down. The result still belongs to the person then; it is the next paid work that is stopped.
    pub fn spent(self, cx: &Outbound, used: Used) -> Option<String> {
        // what a service told strangely must not keep the rest from being written down
        let units: serde_json::Map<String, Value> = used.units.as_object().into_iter().flatten().filter(|(_, n)| n.as_f64().is_some_and(|n| n >= 0.0)).map(|(k, n)| (k.clone(), n.clone())).collect();
        let mut u = json!({"units": units, "ok": used.ok, "shared": used.shared});
        if let Some(c) = used.cost.filter(|c| c["currency"].is_string() && c["amount"].as_f64().is_some_and(|n| n >= 0.0)) {
            u["cost"] = json!({"amount": c["amount"], "currency": c["currency"]});
        }
        if let Some(id) = &self.id {
            return self.settle(cx, json!({"id": id, "use": u}));
        }
        match cx.partner(USAGE) {
            Partner::Absent => return None,
            Partner::Unfit(u) => {
                self.failed(cx, json!({"why": u.why, "message": u.message}));
                return None;
            }
            Partner::Ready(_) => {}
        }
        if let (None, Some(most)) = (u.get("cost"), &self.most) {
            (u["cost"], u["estimated"]) = (most.clone(), json!(true));
        }
        if let (Some(all), Some(more)) = (u.as_object_mut(), self.entry.as_object()) {
            all.extend(more.clone());
        }
        // as this plugin, as the limits do it too: so it may correct the entry later
        match cx.call_as_self("usage.record", u) {
            Ok(a) => a["id"].as_str().map(String::from),
            Err(e) => {
                self.failed(cx, json!({"reason": e.reason, "category": e.category}));
                None
            }
        }
    }

    /// The entry that was written, if one was. Tried again, because saying it twice does nothing twice.
    fn settle(&self, cx: &Outbound, i: Value) -> Option<String> {
        for n in 0..3u64 {
            if n > 0 {
                std::thread::sleep(std::time::Duration::from_millis(100 * n));
            }
            match cx.call_as_self("budgets.settle", i.clone()) {
                Ok(a) => {
                    if a["settled"] != true {
                        self.failed(cx, json!({"why": "not_settled", "written": a["written"]}));
                    }
                    return a["entry"].as_str().map(String::from);
                }
                Err(e) => self.failed(cx, json!({"reason": e.reason, "category": e.category, "try": n + 1})),
            }
        }
        None
    }

    fn failed(&self, cx: &Outbound, why: Value) {
        cx.log(Level::Error, &format!("{}.use_not_written", self.entry["source"].as_str().unwrap_or("spending")), why);
    }
}
