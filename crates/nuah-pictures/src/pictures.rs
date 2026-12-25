// SPDX-License-Identifier: Apache-2.0
//! `@nuah/pictures`: make or edit a picture with whichever maker is there. It keeps nothing. What every maker owes is checked here once:
//! the budget before the call, the pictures after it, and what it cost.
use super::*;
use nuah_spending::Limits;

const POINT: &str = "pictures.maker";
/// The most one picture may weigh.
pub const MAX_PICTURE: usize = 25 * 1024 * 1024;
/// The most all pictures of one answer weigh together: the platform hands over at most 64 MB of JSON, and base64 adds a third.
pub const MAX_TOTAL: usize = 45 * 1024 * 1024;

pub struct Pictures;

/// The pictures a model starts from, as they are after a look at their bytes.
fn given(from: &Value) -> Result<Vec<Value>> {
    let mut out = vec![];
    let mut total = 0;
    for p in from.as_array().into_iter().flatten() {
        let bytes = decode(text(p, "data")).unwrap_or_default();
        let mime = picture_type(&bytes).ok_or_else(|| free("pictures.not_a_picture", "only PNG, JPEG, GIF and WebP pictures can be used"))?;
        total += bytes.len();
        if bytes.len() > MAX_PICTURE || total > MAX_TOTAL {
            return Err(free("pictures.too_big", "a picture is at most 25 MB, and all of them together 45 MB"));
        }
        out.push(json!({"mime": mime, "data": encode(&bytes)}));
    }
    Ok(out)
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
    let makers = cx.call("pictures.makers", json!({}))?["makers"].as_array().cloned().unwrap_or_default();
    let (mut out, mut missing) = (vec![], vec![]);
    for m in &makers {
        match ask(cx, m, "models_op", json!({})) {
            Err(_) => missing.push(json!({"maker": m["id"], "title": m["title"]})),
            Ok(a) => {
                for x in a["models"].as_array().into_iter().flatten().filter(|x| !text(x, "id").is_empty()) {
                    let mut one = json!({"id": format!("{}/{}", text(m, "id"), text(x, "id")), "name": x["name"].as_str().unwrap_or(text(x, "id")), "maker": m["id"]});
                    for k in ["sizes", "max_count", "max_from"] {
                        if !x[k].is_null() {
                            one[k] = x[k].clone();
                        }
                    }
                    out.push(one);
                }
            }
        }
    }
    Ok((makers, out, missing))
}

/// Counting never costs the person the picture: a failure is only logged.
fn count(cx: &Outbound, shared: bool, pictures: usize, cost: &Value, ok: bool) {
    if cx.provider("usage").is_none() {
        return;
    }
    let mut entry = json!({"source": "pictures", "what": "picture", "units": {"pictures": pictures}, "ok": ok});
    if cost.is_object() {
        entry["cost"] = cost.clone();
    }
    if shared {
        entry["shared"] = json!(true);
    }
    if let Err(e) = cx.import("usage", "usage.record", entry) {
        cx.log(Level::Error, "pictures.not_counted", json!({"error": e.message}));
    }
}

fn make(cx: &Outbound, i: &Value) -> Result<Value> {
    let prompt = text(i, "prompt").trim();
    if prompt.is_empty() {
        return Err(free("pictures.no_words", "say what the picture shows"));
    }
    let from = given(&i["from"])?;
    // before the makers are asked for their models, which may already leave the house
    match nuah_spending::ask(cx, "pictures", None) {
        Limits::Allow => {}
        Limits::Refuse(why) => {
            let mut e = free("pictures.over_budget", "the budget does not allow this now");
            e.params["why"] = why;
            return Err(e);
        }
        Limits::Unknown => return Err(charged(nuah_spending::unknown("pictures"), json!(false))),
    }
    let (makers, models, _) = models(cx).map_err(|e| charged(e, json!(false)))?;
    let wanted = text(i, "model");
    let model = models.iter().find(|m| wanted.is_empty() || m["id"] == wanted).ok_or_else(|| free("pictures.no_model", "there is nothing here that makes such pictures"))?;
    let count_asked = i["count"].as_u64().unwrap_or(1);
    let fits = i["size"].as_str().is_none_or(|s| model["sizes"].as_array().is_some_and(|l| l.iter().any(|x| x == s)))
        && count_asked <= model["max_count"].as_u64().unwrap_or(1)
        && from.len() as u64 <= model["max_from"].as_u64().unwrap_or(0);
    if !fits {
        return Err(free("pictures.not_offered", "this model does not make that size, that many, or start from that many pictures"));
    }
    let (maker_id, model_id) = text(model, "id").split_once('/').unwrap_or_default();
    let maker = makers.iter().find(|m| m["id"] == maker_id).ok_or_else(|| Error::internal("a model without its maker"))?;
    // such a maker spends the administrator's key, so its use counts for everybody
    let shared = maker["runs_as"] == "plugin";
    let mut order = json!({"model": model_id, "prompt": prompt, "count": count_asked});
    if let Some(s) = i["size"].as_str() {
        order["size"] = json!(s);
    }
    if !from.is_empty() {
        order["from"] = json!(from);
    }
    let answer = match ask(cx, maker, "make_op", order) {
        Ok(a) => a,
        Err(e) if e.params["charged"] == false => return Err(e),
        Err(e) => {
            count(cx, shared, 0, &e.params["cost"], false);
            let known = e.params["charged"] == true;
            return Err(charged(e, if known { json!(true) } else { json!("unknown") }));
        }
    };
    let cost = &answer["cost"];
    let (good, left) = received(&answer);
    count(cx, shared, good.len(), cost, !good.is_empty());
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
        serde_json::from_value(json!({
            "id": "@nuah/pictures", "version": "0.1.0", "name": "Pictures", "namespaces": ["pictures"],
            "description": "Make or edit a picture with whichever maker is installed. Keeps nothing",
            "requires": {"extension_points": ["pictures.maker@^1"], "capabilities": ["call:pictures.maker"]},
            "imports": {
                "usage": {"plugin": "@nuah/usage", "version": ">=0.1", "operations": ["usage.record"], "optional": true},
                "budgets": nuah_spending::import()},
            "defines": {"extension_points": {"pictures.maker": {"policy": "many", "version": "1.0.0", "input": {"type": "object"},
                "description": "Something that makes pictures. Both operations are the maker's own, outbound, and stand under `operations` of the entry too. `models_op` takes {} and answers {models: [{id, name, sizes?, max_count?, max_from?}]}; what a model does not list it does not do (one picture, from words only). `make_op` takes {model, prompt, count, size?, from?: [{mime, data}]} and answers {pictures: [{mime, data}], cost?: {amount, currency}, left_out?: [{reason, message}]}. A maker that is sure nothing was charged fails with `charged: false` in the error's params; `true` (with `cost` when known) when it was; anything else counts as unknown and is not repeated. An answer over 64 MB of JSON is stopped by the platform after it was paid for, so a maker leaves out what does not fit. `runs_as: plugin` is for a maker that spends the administrator's key: it lets in only the role `plugin:<id of who defines this point>`, so that nobody goes round the budget",
                "data": {"type": "object", "required": ["id", "title", "models_op", "make_op"], "additionalProperties": false, "properties": {
                    "id": {"type": "string", "minLength": 1, "maxLength": 40}, "title": title, "models_op": {"type": "string"}, "make_op": {"type": "string"}, "runs_as": {"type": "string", "enum": ["person", "plugin"]}}}}}},
            "permissions": {"pictures.use": {"description": "Make pictures", "default": ["admin", "member"]}},
            "operations": {
                "pictures.makers": {"kind": "query", "permission": "pictures.use", "description": "What makes pictures here, for you",
                    "output": {"type": "object", "required": ["makers"], "properties": {"makers": {"type": "array", "items": {"type": "object", "required": ["id", "title"]}}}}},
                "pictures.models": {"kind": "outbound", "permission": "pictures.use", "description": "The models you may use and what each can do; `missing` names makers that did not answer",
                    "output": {"type": "object", "required": ["models", "missing"], "properties": {"missing": {"type": "array"}, "models": {"type": "array", "items": {"type": "object", "required": ["id", "name", "maker"], "properties": {
                        "id": {"type": "string"}, "name": {"type": "string"}, "maker": {"type": "string"}, "sizes": {"type": "array", "items": {"type": "string"}}, "max_count": {"type": "integer"}, "max_from": {"type": "integer"}}}}}}},
                "pictures.make": {"kind": "outbound", "permission": "pictures.use", "description": "Make a picture from words, or from words and pictures. Calling twice pays twice: `charged` in an error's params says whether this one was paid (false, true or unknown)",
                    "input": {"type": "object", "required": ["prompt"], "additionalProperties": false, "properties": {"prompt": {"type": "string", "minLength": 1, "maxLength": 8000}, "model": {"type": "string", "maxLength": 300}, "size": {"type": "string", "maxLength": 40},
                        "count": {"type": "integer", "minimum": 1, "maximum": 8}, "from": {"type": "array", "maxItems": 16, "items": picture}}},
                    "output": {"type": "object", "required": ["pictures", "model"], "properties": {"pictures": {"type": "array", "items": picture}, "model": {"type": "string"}, "cost": cost, "left_out": {"type": "array", "items": {"type": "object", "required": ["reason", "message"]}}}},
                    "effects": {"changes": "Makes pictures and hands them over", "external": "Sends your words and pictures to the service that makes them", "cost": "What the service charges for a picture", "recovery": "irreversible", "retry": "unsafe", "cancel": "finishes"},
                    "reasons": {"pictures.no_words": "Say what the picture shows", "pictures.no_model": "Nothing here makes such pictures", "pictures.not_offered": "This model does not offer that", "pictures.over_budget": "The budget does not allow this now", "pictures.budget_unknown": "The spending limits could not be checked",
                        "pictures.not_a_picture": "That is not a picture this can use", "pictures.too_big": "The picture is too large", "pictures.nothing_came": "The answer held no picture"}}
            }
        }))
        .expect("the pictures manifest")
    }

    fn bind(&self, b: &mut Bindings) {
        b.op("pictures.makers", |tx, _| {
            let mine: Vec<Value> = tx.callable();
            let may = |plugin: &Value, op: &Value| mine.iter().any(|o| o["plugin"] == *plugin && o["operation"] == *op);
            let mut out: Vec<Value> = vec![];
            for p in tx.provided(POINT)? {
                let m = &p["data"];
                let theirs = m["runs_as"] == "plugin" || (may(&p["plugin"], &m["models_op"]) && may(&p["plugin"], &m["make_op"]));
                // a slash parts the maker from its model
                if theirs && !text(m, "id").contains('/') && !out.iter().any(|o| o["id"] == m["id"]) {
                    out.push(m.clone());
                }
            }
            Ok(json!({"makers": out}))
        });
        b.outbound("pictures.models", |cx, _| {
            let (_, models, missing) = models(cx)?;
            Ok(json!({"models": models, "missing": missing}))
        });
        b.outbound("pictures.make", |cx, i| make(cx, &i));
    }
}
