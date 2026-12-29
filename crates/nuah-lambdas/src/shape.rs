// SPDX-License-Identifier: Apache-2.0
//! The shape of an input: made from an example, and checked.
use serde_json::{json, Map, Value};

const DEEPEST: usize = 8;

/// What inputs like this one look like. Every field of the example is needed, and no other is taken: a wrong name is then told, not swallowed.
pub fn of(example: &Value) -> Value {
    deep(example, 0)
}
fn deep(v: &Value, at: usize) -> Value {
    if at > DEEPEST {
        return json!({});
    }
    match v {
        Value::Null => json!({}),
        Value::Bool(_) => json!({"type": "boolean"}),
        // 3 today may be 3.5 tomorrow
        Value::Number(_) => json!({"type": "number"}),
        Value::String(_) => json!({"type": "string"}),
        Value::Array(all) => {
            let mut kinds: Vec<Value> = all.iter().map(|v| deep(v, at + 1)).collect();
            kinds.dedup();
            match &kinds[..] {
                [one] => json!({"type": "array", "items": one}),
                _ => json!({"type": "array"}),
            }
        }
        Value::Object(o) => {
            let fields: Map<String, Value> = o.iter().map(|(k, v)| (k.clone(), deep(v, at + 1))).collect();
            json!({"type": "object", "additionalProperties": false, "properties": fields, "required": o.keys().collect::<Vec<_>>()})
        }
    }
}

/// What does not fit, in words.
pub fn wrong(shape: &Value, input: &Value) -> Option<String> {
    nuah_kernel::schema::validate(shape, input).err().map(|e| e.message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_example_makes_a_shape_that_it_fits_and_others_do_not() {
        let example = json!({"place": "Riyadh", "days": 3, "deep": {"on": true, "all": [{"a": 1}, {"a": 2.5}]}, "mixed": [1, "a"], "empty": [], "open": null});
        let s = of(&example);
        assert_eq!(nuah_kernel::schema::unsupported(&s), [""; 0]);
        assert_eq!(wrong(&s, &example), None);
        assert_eq!(s["properties"]["deep"]["properties"]["all"]["items"]["required"], json!(["a"]));
        let but = |path: &str, v: Value| {
            let mut i = example.clone();
            *i.pointer_mut(path).unwrap() = v;
            wrong(&s, &i)
        };
        assert_eq!(but("/days", json!(3.5)), None);
        assert_eq!(but("/open", json!("anything")), None);
        assert!(but("/place", json!(5)).unwrap().contains("place"));
        assert!(but("/deep/all/1/a", json!("x")).is_some());
        assert!(wrong(&s, &json!({"place": "x"})).is_some());
        assert!(wrong(&of(&json!({})), &json!({"place": "x"})).is_some());
    }
}
