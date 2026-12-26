// SPDX-License-Identifier: Apache-2.0
//! `@nuah/pictures`: make or edit a picture with whichever maker is there. It keeps nothing. What every maker owes is checked here once:
//! the budget before the call, the pictures after it, and what it cost.
//!
//! Nobody may go round that to the maker, so a maker is closed in one of two ways. One that spends the administrator's key lets in only
//! this plugin. One that spends a person's own key must run as that person, or it could not open the key; it lets in only who brings a
//! pass, and gives passes only to this plugin. A maker that is open to the person is not used at all.
use super::*;
use nuah_spending::{Limits, Most, Spend, Stopped, Used};

/// The contract of the point, in the words whoever writes a maker reads.
const MAKER: &str = "Something that makes pictures. Its operations are its own and stand under `operations` of the entry too. \
`models_op` (outbound) takes {} and answers {models: [{id, name, sizes?, max_count?, max_from?, options?, mask?, marks?, shared?, account?, price?, free?}]}; what a model does not list it does not do (one picture, from words only). \
`options` names what else can be chosen: {<name>: {values: [text]} or {min, max} for whole numbers}; common names are shape (16:9), resolution (2K), quality, background, format, compression and seed. \
`mask`: it takes a PNG as large as the first picture of `from`, see-through where that may change. `marks`: it takes that picture with a person's marks drawn on it. `shared`: it spends the installation's money, not the person's. \
`account`, {type, id}: the connection or key it is paid with, so a limit can be for one. `price`, {amount, currency}: the most one picture can cost, where that is known; `free`: the service itself says it costs nothing, never for a price that is only missing. These three are kept for the limits and shown to nobody. A maker that names an `account` is given `hold` with the order while limits are installed: the reservation, for the one paid call it makes with `aiaccounts.call`. \
`make_op` (outbound) takes {model, prompt, count, size?, options?, from?: [{mime, data}], mask?: {mime, data}, marks?: {mime, data}, hold?, pass?} and answers {pictures: [{mime, data}], cost?: {amount, currency}, left_out?: [{reason, message}]}. \
When some of several pictures fail it answers the good ones and names the others. A maker that is sure nothing was charged fails with `charged: false` in the error's params; `true` (with `cost` when known) when it was; anything else counts as unknown and is not repeated. \
An answer over 64 MB of JSON is stopped by the platform after it was paid for, so a maker leaves out what does not fit. \
The limits are asked and the use is counted by who defines this point: a maker does neither, and nobody else may reach `make_op`. A maker is closed in one of two ways, and one that is open to the person is not used. \
`runs_as: plugin`, for the administrator's key: both operations let in only the role `plugin:<id of who defines this point>`. \
`runs_as: person` (or left out), for a person's own key: `models_op` and `make_op` run as the person, and `pass_op`, in the same namespace, lets in only that role. \
`pass_op` takes {model, count, from, mask, marks, size?, options?} (`from` a number, `mask` and `marks` yes or no) and answers {pass}: a new word nobody can guess (mark it x-secret), written down with those terms, with the person (`acting_for` of the caller, never a field of the input) and with an end some minutes away. \
`make_op` first takes the pass away in a command of its own, and refuses with `charged: false` unless it was there, had not ended, was for this very person and for exactly this order; only then does it open the key";
const POINT: &str = "pictures.maker";
/// The person's own setting: the model for a picture when none is named.
const CHOICE: &str = "pictures.model";
/// What the limits need to know of a model, beside what is listed of it.
const MONEY: &str = "money";
/// The most one picture may weigh.
pub const MAX_PICTURE: usize = 25 * 1024 * 1024;
/// The most all pictures of one answer weigh together: the platform hands over at most 64 MB of JSON, and base64 adds a third.
pub const MAX_TOTAL: usize = 45 * 1024 * 1024;

pub struct Pictures;

/// A picture somebody hands in, as it is after a look at its bytes. `total` is the weight of all of them so far.
fn given(p: &Value, total: &mut usize) -> Result<Value> {
    let bytes = decode(text(p, "data")).unwrap_or_default();
    let mime = picture_type(&bytes).ok_or_else(|| free("pictures.not_a_picture", "only PNG, JPEG, GIF and WebP pictures can be used"))?;
    *total += bytes.len();
    if bytes.len() > MAX_PICTURE || *total > MAX_TOTAL {
        return Err(free("pictures.too_big", "a picture is at most 25 MB, and all of them together 45 MB"));
    }
    Ok(json!({"mime": mime, "data": encode(&bytes)}))
}

/// The good pictures of an answer, and why the others are not handed on.
fn received(answer: &Value) -> (Vec<Value>, Vec<Value>) {
    let mut left: Vec<Value> = answer["left_out"].as_array().cloned().unwrap_or_default();
    let mut good = vec![];
    let mut total = 0;
    for p in answer["pictures"].as_array().into_iter().flatten() {
        let bytes = decode(text(p, "data")).unwrap_or_default();
        match picture_type(&bytes) {
            None => left.push(json!({"reason": "pictures.not_a_picture", "message": "what came back is not a picture"})),
            Some(_) if bytes.len() > MAX_PICTURE || total + bytes.len() > MAX_TOTAL => left.push(json!({"reason": "pictures.too_big", "message": "the picture is larger than can be handed on"})),
            Some(mime) => {
                total += bytes.len();
                good.push(json!({"mime": mime, "data": encode(&bytes)}));
            }
        }
    }
    (good, left)
}

/// Ask a maker, as the person, or as this plugin when the maker answers to nobody else.
fn ask(cx: &Outbound, maker: &Value, op: &str, input: Value) -> Result<Value> {
    if maker["runs_as"] == "plugin" {
        cx.call_as_self(text(maker, op), input)
    } else {
        cx.call(text(maker, op), input)
    }
}

fn models(cx: &Outbound) -> Result<(Vec<Value>, Vec<Value>, Vec<Value>)> {
    let known = cx.call("pictures.makers", json!({}))?;
    let makers = known["makers"].as_array().cloned().unwrap_or_default();
    let (mut out, mut missing) = (vec![], vec![]);
    for m in known["left_out"].as_array().into_iter().flatten() {
        missing.push(json!({"maker": m["id"], "title": m["title"], "why": m["why"]}));
    }
    for m in &makers {
        match ask(cx, m, "models_op", json!({})) {
            Err(_) => missing.push(json!({"maker": m["id"], "title": m["title"], "why": "no_answer"})),
            Ok(a) => out.extend(a["models"].as_array().into_iter().flatten().filter(|x| !text(x, "id").is_empty()).map(|x| model(m, x))),
        }
    }
    Ok((makers, out, missing))
}

/// A model as it is listed: what it offers, and whose money it spends.
fn model(maker: &Value, x: &Value) -> Value {
    let mut one = json!({"id": format!("{}/{}", text(maker, "id"), text(x, "id")), "name": x["name"].as_str().unwrap_or(text(x, "id")), "maker": maker["id"],
        // a maker that runs as itself spends the administrator's key
        "shared": maker["runs_as"] == "plugin" || x["shared"] == true});
    for k in ["sizes", "max_count", "max_from"] {
        if !x[k].is_null() {
            one[k] = x[k].clone();
        }
    }
    for k in ["mask", "marks"] {
        if x[k] == true {
            one[k] = json!(true);
        }
    }
    let usable = |o: &Value| o["values"].is_array() || (o["min"].is_i64() && o["max"].is_i64());
    let options: serde_json::Map<String, Value> = x["options"].as_object().into_iter().flatten().filter(|(_, o)| usable(o)).map(|(k, o)| (k.clone(), o.clone())).collect();
    if !options.is_empty() {
        one["options"] = Value::Object(options);
    }
    one[MONEY] = json!({"account": x["account"], "price": x["price"], "free": x["free"] == true});
    one
}

/// The first thing asked for that this model does not offer.
fn not_offered(model: &Value, i: &Value) -> Option<String> {
    let most = |k: &str, none: u64| model[k].as_u64().unwrap_or(none);
    let takes = |k: &str, v: &Value| {
        let o = &model["options"][k];
        match v.as_i64() {
            Some(n) => o["min"].as_i64().is_some_and(|min| min <= n) && o["max"].as_i64().is_some_and(|max| n <= max),
            None => o["values"].as_array().is_some_and(|l| l.contains(v)),
        }
    };
    if !i["size"].is_null() && !model["sizes"].as_array().is_some_and(|l| l.contains(&i["size"])) {
        return Some("size".into());
    }
    if i["count"].as_u64().unwrap_or(1) > most("max_count", 1) {
        return Some("count".into());
    }
    if i["from"].as_array().map_or(0, |f| f.len()) as u64 > most("max_from", 0) {
        return Some("from".into());
    }
    if let Some(k) = ["mask", "marks"].into_iter().find(|k| !i[*k].is_null() && model[*k] != true) {
        return Some(k.into());
    }
    i["options"].as_object().into_iter().flatten().find(|(k, v)| !takes(k, v)).map(|(k, _)| k.clone())
}

/// The model for this picture: the one named now, else the person's own choice, else the administrator's. With none chosen it is the first
/// one, as long as all are from one maker and spend the same money; otherwise somebody has to choose. A choice that is gone is said, and
/// nothing else is paid for in its place.
fn choose<'a>(cx: &Outbound, models: &'a [Value], named: &str) -> Result<&'a Value> {
    let none = || free("pictures.no_model", "there is nothing here that makes such pictures");
    let find = |id: &str| models.iter().find(|m| m["id"] == id);
    if !named.is_empty() {
        return find(named).ok_or_else(none);
    }
    let first = models.first().ok_or_else(none)?;
    let unsure = || free("pictures.choose", "there are several models; choose one");
    let mine = match cx.partner("prefs") {
        Partner::Absent => Value::Null,
        // there may be a choice, and it cannot be read
        Partner::Unfit(_) => return Err(unsure()),
        Partner::Ready(_) => cx.import("prefs", "prefs.get", json!({})).map_err(|_| unsure())?[CHOICE].clone(),
    };
    let settings = cx.settings();
    if let Some(id) = [mine.as_str().unwrap_or(""), text(&settings, "model")].into_iter().find(|t| !t.trim().is_empty()) {
        return find(id).ok_or_else(|| {
            let mut e = free("pictures.gone", "the model that was chosen is not here now; choose another");
            e.params["model"] = json!(id);
            e
        });
    }
    if models.iter().any(|m| m["maker"] != first["maker"] || m["shared"] != first["shared"]) {
        return Err(unsure());
    }
    Ok(first)
}

/// Ask a maker that works with the person's own key to let this one picture through. It hears who it is for from the platform, and what it
/// will cost money for from here; not the words, which it does not need yet.
fn pass(cx: &Outbound, maker: &Value, order: &Value) -> Result<Value> {
    let mut terms = json!({"model": order["model"], "count": order["count"], "from": order["from"].as_array().map_or(0, |f| f.len()), "mask": order["mask"].is_object(), "marks": order["marks"].is_object()});
    for k in ["size", "options"] {
        if !order[k].is_null() {
            terms[k] = order[k].clone();
        }
    }
    let p = cx.call_as_self(text(maker, "pass_op"), terms)?["pass"].clone();
    if text(&json!({"pass": p}), "pass").is_empty() {
        return Err(free("pictures.no_pass", "whoever makes these pictures did not let this one through"));
    }
    Ok(p)
}

fn make(cx: &Outbound, i: &Value) -> Result<Value> {
    let prompt = text(i, "prompt").trim();
    if prompt.is_empty() {
        return Err(free("pictures.no_words", "say what the picture shows"));
    }
    let mut total = 0;
    let from = i["from"].as_array().into_iter().flatten().map(|p| given(p, &mut total)).collect::<Result<Vec<_>>>()?;
    let mut order = json!({"prompt": prompt, "count": i["count"].as_u64().unwrap_or(1)});
    for k in ["mask", "marks"].into_iter().filter(|k| !i[*k].is_null()) {
        let p = given(&i[k], &mut total)?;
        if from.is_empty() {
            return Err(free("pictures.no_picture", "a mask or marks belong to a picture: say which one to change"));
        }
        if k == "mask" && p["mime"] != "image/png" {
            return Err(free("pictures.not_a_picture", "a mask is a PNG picture, see-through where the picture may change"));
        }
        order[k] = p;
    }
    if !from.is_empty() {
        order["from"] = json!(from);
    }
    let over = |reason: Value| {
        let mut e = free("pictures.over_budget", "the budget does not allow this now");
        e.params["why"] = reason;
        e
    };
    let unsure = || charged(nuah_spending::unknown("pictures"), json!(false));
    // Not the last word: which model it will be is not known yet, and one that is free is made whatever the limit. Limits that cannot be read
    // stop it here, before the makers are asked for their models, which may already leave the house.
    let refused = match nuah_spending::look(cx, "pictures", "picture") {
        Limits::Allow => None,
        Limits::Refuse(reason) => Some(reason),
        Limits::Unknown => return Err(unsure()),
    };
    let found = models(cx).map_err(|e| charged(e, json!(false)));
    let chosen = found.as_ref().map_err(Clone::clone).and_then(|(makers, models, _)| Ok((makers, choose(cx, models, text(i, "model"))?)));
    let (makers, model) = match (refused, chosen) {
        (Some(reason), chosen) if !chosen.as_ref().is_ok_and(|(_, m)| m[MONEY]["free"] == true) => return Err(over(reason)),
        (_, chosen) => chosen?,
    };
    if let Some(what) = not_offered(model, i) {
        let mut e = free("pictures.not_offered", "this model does not offer that");
        e.params["what"] = json!(what);
        return Err(e);
    }
    // now it is known what it is paid with and what it can cost, so this is what counts, also for two at the same moment
    let (money, times) = (&model[MONEY], order["count"].as_u64().unwrap_or(1) as u32);
    let currency = text(&money["price"], "currency");
    let currency = if currency.is_empty() && money["free"] == true { "USD" } else { currency };
    let most = match money["price"]["amount"].as_f64() {
        _ if money["free"] == true => Most::Free { currency },
        Some(one) if one > 0.0 && !currency.is_empty() => Most::UpTo { amount: one * f64::from(times), currency },
        _ => Most::Unknown,
    };
    let item = money["account"].is_object().then(|| (text(&money["account"], "type"), text(&money["account"], "id")));
    let stopped = |s| match s {
        Stopped::Refused { reason, .. } => over(reason),
        Stopped::Unknown => unsure(),
    };
    let mut kept = nuah_spending::reserve_for(cx, Spend { source: "pictures", what: "picture", times, item, most }, model["id"].as_str()).map_err(stopped)?;
    if item.is_some() {
        if let Some(hold) = kept.hold(cx).map_err(stopped)? {
            order["hold"] = json!(hold);
        }
    }
    let mut used = None;
    let made = paid(cx, i, makers, model, order, &mut used);
    match used {
        Some(used) => drop(kept.spent(cx, used)),
        None => kept.nothing_spent(cx),
    }
    made
}

/// The part of [`make`] with money kept aside. `used` stays empty while nothing can have been spent.
fn paid(cx: &Outbound, i: &Value, makers: &[Value], model: &Value, mut order: Value, used: &mut Option<Used>) -> Result<Value> {
    let (maker_id, model_id) = text(model, "id").split_once('/').unwrap_or_default();
    let maker = makers.iter().find(|m| m["id"] == maker_id).ok_or_else(|| Error::internal("a model without its maker"))?;
    // what is spent with the administrator's key counts for everybody
    let shared = model["shared"] == true;
    order["model"] = json!(model_id);
    if let Some(s) = i["size"].as_str() {
        order["size"] = json!(s);
    }
    if i["options"].as_object().is_some_and(|o| !o.is_empty()) {
        order["options"] = i["options"].clone();
    }
    if maker["runs_as"] != "plugin" {
        order["pass"] = pass(cx, maker, &order).map_err(|e| charged(e, json!(false)))?;
    }
    let answer = match ask(cx, maker, "make_op", order) {
        Ok(a) => a,
        Err(e) if e.params["charged"] == false => return Err(e),
        Err(e) => {
            *used = Some(Used { units: json!({"pictures": 0}), cost: e.params.get("cost").cloned(), ok: false, shared });
            let known = e.params["charged"] == true;
            return Err(charged(e, if known { json!(true) } else { json!("unknown") }));
        }
    };
    let cost = &answer["cost"];
    let (good, left) = received(&answer);
    *used = Some(Used { units: json!({"pictures": good.len()}), cost: answer.get("cost").cloned(), ok: !good.is_empty(), shared });
    if good.is_empty() {
        let first = left.first().cloned().unwrap_or_else(|| json!({"reason": "pictures.nothing_came", "message": "the answer held no picture"}));
        let mut e = charged(Error::reason(Category::Internal, text(&first, "reason"), text(&first, "message")), json!(true));
        if cost.is_object() {
            e.params["cost"] = cost.clone();
        }
        return Err(e);
    }
    let mut out = json!({"pictures": good, "model": model["id"], "left_out": left});
    if cost.is_object() {
        out["cost"] = cost.clone();
    }
    Ok(out)
}

impl Plugin for Pictures {
    fn manifest(&self) -> Manifest {
        let picture = json!({"type": "object", "required": ["mime", "data"], "additionalProperties": false, "properties": {"mime": {"type": "string", "maxLength": 100}, "data": {"type": "string", "description": "base64"}}});
        let title = json!({"type": "object", "required": ["en"], "properties": {"en": {"type": "string"}, "ar": {"type": "string"}}});
        let cost = json!({"type": "object", "required": ["amount", "currency"], "properties": {"amount": {"type": "number"}, "currency": {"type": "string"}}});
        let mut imports = nuah_spending::imports();
        imports["prefs"] = json!({"plugin": "@nuah/prefs", "version": ">=0.5, <1", "operations": ["prefs.get"], "optional": true});
        serde_json::from_value(json!({
            "id": "@nuah/pictures", "version": "0.1.0", "name": "Pictures", "namespaces": ["pictures"],
            "description": "Make or edit a picture with whichever maker is installed. Keeps nothing",
            "requires": {"extension_points": ["pictures.maker@^1"], "capabilities": ["call:pictures.maker"]},
            "imports": imports,
            "settings_schema": {"type": "object", "additionalProperties": false, "properties": {
                "model": {"type": "string", "maxLength": 300, "title": "Model for whoever chose none", "description": "The id of a model, as pictures.models lists it. Needed when several plugins make pictures", "x-tier": "owner", "x-apply": "live"}}},
            "person_settings": {"type": "object", "properties": {CHOICE: {"type": "string", "maxLength": 300, "default": "", "x-group": "behaviour",
                "x-label": {"en": "Model that makes your pictures", "ar": "النموذج الذي يصنع صورك"}}}},
            "defines": {"extension_points": {"pictures.maker": {"policy": "many", "version": "1.1.0", "input": {"type": "object"},
                "description": MAKER,
                "data": {"type": "object", "required": ["id", "title", "models_op", "make_op"], "additionalProperties": false, "properties": {
                    "id": {"type": "string", "minLength": 1, "maxLength": 40}, "title": title, "models_op": {"type": "string"}, "make_op": {"type": "string"}, "pass_op": {"type": "string"}, "runs_as": {"type": "string", "enum": ["person", "plugin"]}}}}}},
            "permissions": {"pictures.use": {"description": "Make pictures", "default": ["admin", "member"]}},
            "operations": {
                "pictures.makers": {"kind": "query", "permission": "pictures.use", "description": "What makes pictures here, for you. `left_out` names makers that cannot be used and why: `open` (anybody could go round the limits to it), `two_of_one_name` or `bad_name`",
                    "output": {"type": "object", "required": ["makers", "left_out"], "properties": {"makers": {"type": "array", "items": {"type": "object", "required": ["id", "title"]}}, "left_out": {"type": "array", "items": {"type": "object", "required": ["id", "why"]}}}}},
                "pictures.models": {"kind": "outbound", "permission": "pictures.use", "description": "The models you may use, what each can do and whether it spends the installation's money (`shared`). `chosen` is the one used when you name none (null when you have to choose, or the choice is gone); `missing` names makers that did not answer or cannot be used",
                    "output": {"type": "object", "required": ["models", "missing", "chosen"], "properties": {"chosen": {"type": ["string", "null"]}, "missing": {"type": "array"}, "models": {"type": "array", "items": {"type": "object", "required": ["id", "name", "maker", "shared"], "properties": {
                        "id": {"type": "string"}, "name": {"type": "string"}, "maker": {"type": "string"}, "sizes": {"type": "array", "items": {"type": "string"}}, "max_count": {"type": "integer"}, "max_from": {"type": "integer"}, "shared": {"type": "boolean"}, "mask": {"type": "boolean"}, "marks": {"type": "boolean"}, "options": {"type": "object"}}}}}}},
                "pictures.make": {"kind": "outbound", "permission": "pictures.use", "description": "Make a picture from words, or from words and pictures. Calling twice pays twice: `charged` in an error's params says whether this one was paid (false, true or unknown)",
                    "input": {"type": "object", "required": ["prompt"], "additionalProperties": false, "properties": {"prompt": {"type": "string", "minLength": 1, "maxLength": 8000}, "model": {"type": "string", "maxLength": 300}, "size": {"type": "string", "maxLength": 40},
                        "options": options(), "mask": picture, "marks": picture,
                        "count": {"type": "integer", "minimum": 1, "maximum": 8}, "from": {"type": "array", "maxItems": 16, "items": picture}}},
                    "output": {"type": "object", "required": ["pictures", "model"], "properties": {"pictures": {"type": "array", "items": picture}, "model": {"type": "string"}, "cost": cost, "left_out": {"type": "array", "items": {"type": "object", "required": ["reason", "message"]}}}},
                    "effects": {"changes": "Makes pictures and hands them over", "external": "Sends your words and pictures to the service that makes them", "cost": "What the service charges for a picture", "recovery": "irreversible", "retry": "unsafe", "cancel": "finishes"},
                    "reasons": {"pictures.no_words": "Say what the picture shows", "pictures.no_model": "Nothing here makes such pictures", "pictures.choose": "There are several models; choose one", "pictures.gone": "The model that was chosen is not here now",
                        "pictures.no_picture": "A mask or marks need the picture they belong to", "pictures.no_pass": "Whoever makes these pictures did not let this one through", "pictures.not_offered": "This model does not offer that", "pictures.over_budget": "The budget does not allow this now", "pictures.budget_unknown": "The spending limits could not be checked",
                        "pictures.not_a_picture": "That is not a picture this can use", "pictures.too_big": "The picture is too large", "pictures.nothing_came": "The answer held no picture"}}
            }
        }))
        .expect("the pictures manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("pictures.makers", |tx, _| {
            let mine: Vec<Value> = tx.callable();
            let may = |plugin: &Value, op: &Value| mine.iter().any(|o| o["plugin"] == *plugin && o["operation"] == *op);
            let space = |op: &Value| op.as_str().and_then(|o| o.split('.').next()).map(String::from);
            let all = tx.provided(POINT)?;
            let (mut makers, mut left): (Vec<Value>, Vec<Value>) = (vec![], vec![]);
            for p in &all {
                let (by, m) = (&p["plugin"], &p["data"]);
                let own = m["runs_as"] != "plugin";
                if own && !(may(by, &m["models_op"]) && may(by, &m["make_op"])) {
                    continue; // not for this person
                }
                // a pass counts only from the maker itself, and nobody else can own its namespace
                let closed = if own { space(&m["pass_op"]) == space(&m["make_op"]) && !may(by, &m["pass_op"]) } else { !may(by, &m["make_op"]) };
                let why = if text(m, "id").contains('/') {
                    "bad_name" // a slash parts the maker from its model
                } else if all.iter().filter(|o| o["data"]["id"] == m["id"]).count() > 1 {
                    "two_of_one_name"
                } else if !closed {
                    "open"
                } else {
                    makers.push(m.clone());
                    continue;
                };
                left.push(json!({"id": m["id"], "title": m["title"], "why": why}));
            }
            Ok(json!({"makers": makers, "left_out": left}))
        });
        b.outbound("pictures.models", |cx, _| {
            let (_, mut models, missing) = models(cx)?;
            let chosen = choose(cx, &models, "").map_or(Value::Null, |m| m["id"].clone());
            for m in &mut models {
                m.as_object_mut().map(|m| m.remove(MONEY));
            }
            Ok(json!({"models": models, "missing": missing, "chosen": chosen}))
        });
        b.outbound("pictures.make", |cx, i| make(cx, &i));
    }
}
