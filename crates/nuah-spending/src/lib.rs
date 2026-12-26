// SPDX-License-Identifier: Apache-2.0
//! The one question every plugin that spends money asks before it does: do the limits allow this? A library, not a plugin: whoever uses it
//! imports `@nuah/budgets` as an optional partner under the alias `budgets`, with [`import`].
//!
//! Without limits installed, or with them switched off, work goes on: that is what the operator chose. With limits that are switched on and
//! cannot answer, it stops, because the operator wants a limit and it does not hold.
//!
//! [`ask`] only looks. A plugin whose work costs money keeps it aside instead, with [`reserve`]: only then do limits hold when two call at
//! the same moment.

mod reserve;
pub use reserve::{imports, reserve, reserve_for, Most, Reserved, Spend, Stopped, Used};

use nuah_kernel::telemetry::Level;
use nuah_kernel::*;
use serde_json::{json, Value};

const ALIAS: &str = "budgets";
/// What a person reads when the limits cannot be checked.
pub const UNKNOWN: &str = "The spending limits could not be checked, so nothing was sent. An administrator repairs the budgets plugin, or switches it off to go on without limits.";

/// The import for the manifest. One range for everybody who spends: a release outside it stops the work until somebody has looked.
pub fn import() -> Value {
    json!({"plugin": "@nuah/budgets", "version": ">=0.1.0, <2.0.0", "operations": ["budgets.check"], "optional": true})
}

#[derive(Debug, Clone, PartialEq)]
pub enum Limits {
    Allow,
    /// Used up, with the words of the limit.
    Refuse(Value),
    /// They are switched on and cannot say. Refuse with [`unknown`].
    Unknown,
}

/// Ask before anything is sent. `source` is the namespace that spends; `cost` is what it will cost, where that is known.
pub fn ask(cx: &Outbound, source: &str, cost: Option<&Value>) -> Limits {
    let mut question = json!({"source": source});
    if let Some(cost) = cost {
        question["cost"] = cost.clone();
    }
    check(cx, source, question)
}

/// A first look, for work that has to go out and ask something before it knows what it will be spent on. It stops what is used up already for
/// this kind of use; a limit on one item is only counted by [`reserve`], which comes after it, before anything is paid.
pub fn look(cx: &Outbound, source: &str, what: &str) -> Limits {
    check(cx, source, json!({"source": source, "what": what}))
}

fn check(cx: &Outbound, source: &str, question: Value) -> Limits {
    let unsure = |why: Value| {
        cx.log(Level::Error, &format!("{source}.budget_unknown"), why);
        Limits::Unknown
    };
    match cx.partner(ALIAS) {
        Partner::Absent => return Limits::Allow,
        Partner::Unfit(u) => return unsure(json!({"why": u.why, "message": u.message})),
        Partner::Ready(_) => {}
    }
    match cx.import(ALIAS, "budgets.check", question) {
        Ok(a) if a["allowed"] == true => Limits::Allow,
        Ok(a) if a["allowed"] == false => Limits::Refuse(a["reason"].clone()),
        Ok(_) => unsure(json!({"why": "no_clear_answer"})),
        Err(e) => unsure(json!({"why": "failed", "category": e.category, "reason": e.reason})),
    }
}

/// The refusal for [`Limits::Unknown`]. Not `Internal`: over HTTP that would hide the reason and the way out.
pub fn unknown(source: &str) -> Error {
    Error::reason(Category::Unsupported, &format!("{source}.budget_unknown"), UNKNOWN)
}
