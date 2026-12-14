//! Reading a JSON Schema for the form: each field's kind, label and widget, and the value at a
//! path, as sokkel-ui's `SchemaForm.shared.ts` and `read.ts` read them.

use serde_json::{Map, Value};

/// A field's place in the value: its keys from the root.
pub type SchemaPath = Vec<String>;

/// A path as a JSON pointer (`/retry/attempts`), escaped as RFC 6901 says.
pub fn pointer(path: &[String]) -> String {
    path.iter()
        .map(|k| format!("/{}", k.replace('~', "~0").replace('/', "~1")))
        .collect()
}

/// The value at `path`, if there is one.
pub fn value_at<'v>(value: &'v Value, path: &[String]) -> Option<&'v Value> {
    path.iter().try_fold(value, |v, k| match v {
        Value::Object(m) => m.get(k),
        Value::Array(a) => k.parse::<usize>().ok().and_then(|i| a.get(i)),
        _ => None,
    })
}

/// `next` put at `path`, objects made on the way; none takes the key out.
pub fn set_at(value: &mut Value, path: &[String], next: Option<Value>) {
    let Some((last, lead)) = path.split_last() else {
        if let Some(n) = next {
            *value = n;
        }
        return;
    };
    let mut at = value;
    for k in lead {
        if !at.is_object() {
            *at = Value::Object(Map::new());
        }
        at = at
            .as_object_mut()
            .expect("an object")
            .entry(k.clone())
            .or_insert_with(|| Value::Object(Map::new()));
    }
    if !at.is_object() {
        *at = Value::Object(Map::new());
    }
    let m = at.as_object_mut().expect("an object");
    match next {
        Some(n) => {
            m.insert(last.clone(), n);
        }
        None => {
            m.remove(last);
        }
    }
}

/// Whether a value is given: present, not null and not an empty string.
pub fn given(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// A value written as JSON writes it, a string in its quotes.
pub fn literal(value: &Value) -> String {
    value.to_string()
}

/// A number as JSON holds it: a whole one as an integer.
pub fn number_value(n: f64, integer: bool) -> Value {
    if (integer || n.fract() == 0.0) && n.abs() < 9.0e15 {
        Value::from(n as i64)
    } else {
        serde_json::Number::from_f64(n).map_or(Value::Null, Value::Number)
    }
}

/// The schema's types: the main ones, and whether `null` is among them.
pub fn types(schema: &Value) -> (Vec<String>, bool) {
    let list: Vec<String> = match schema.get("type") {
        Some(Value::String(t)) => vec![t.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(|t| t.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    };
    let nullable = list.iter().any(|t| t == "null");
    (list.into_iter().filter(|t| t != "null").collect(), nullable)
}

/// The schema a field stands on: a `$ref` into the root's `$defs` or `definitions` followed, the
/// field's own keys kept over it.
pub fn field_schema(schema: &Value, root: &Value) -> Value {
    let mut at = schema.clone();
    for _ in 0..16 {
        let Some(r) = at.get("$ref").and_then(Value::as_str) else {
            break;
        };
        let target = r
            .strip_prefix("#/")
            .and_then(|p| p.split('/').try_fold(root, |v, k| v.get(k)))
            .cloned();
        let Some(Value::Object(mut base)) = target else {
            break;
        };
        if let Value::Object(own) = &at {
            for (k, v) in own {
                if k != "$ref" {
                    base.insert(k.clone(), v.clone());
                }
            }
        }
        at = Value::Object(base);
    }
    at
}

/// What a field is drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Object,
    Enum,
    Boolean,
    Number,
    Text,
    LongText,
    /// Lists, records, sets of choices, maps, choices of scalar types and the rest: edited as JSON
    /// here (sokkel-tui draws no blocks for them yet).
    Json,
}

/// The kind of a field.
pub fn kind_of(at: &Value, root: &Value) -> Kind {
    let (main, _) = types(at);
    if at.get("properties").is_some() {
        return Kind::Object;
    }
    if at.get("enum").is_some() {
        return Kind::Enum;
    }
    if main.len() != 1 {
        return Kind::Json;
    }
    let _ = root;
    match main[0].as_str() {
        "boolean" => Kind::Boolean,
        "number" | "integer" => Kind::Number,
        "string" => {
            let long = at.get("maxLength").and_then(Value::as_u64).unwrap_or(0) > 200
                || at.get("format").and_then(Value::as_str) == Some("markdown")
                || at.get("contentMediaType").is_some();
            if long { Kind::LongText } else { Kind::Text }
        }
        _ => Kind::Json,
    }
}

/// Whether a field takes half a row in the grid: numbers, choices, switches, dates and short text.
pub fn short(at: &Value, kind: Kind) -> bool {
    match kind {
        Kind::Number | Kind::Enum | Kind::Boolean => true,
        Kind::Text => {
            matches!(at.get("format").and_then(Value::as_str), Some("date") | Some("email"))
                || at.get("maxLength").and_then(Value::as_u64).is_some_and(|m| m <= 64)
                || at.get("pattern").is_some()
        }
        _ => false,
    }
}

/// A built-in widget a field is drawn with in place of the form's own control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaWidget {
    Vector,
    Color,
    Slider,
    Reference,
}

/// How many numbers a vector holds: a list of numbers whose `minItems` and `maxItems` are one
/// length from 2 to 4.
pub fn vector_length(at: &Value, root: &Value) -> Option<usize> {
    let items = field_schema(at.get("items")?, root);
    let (main, _) = types(&items);
    if main.len() != 1 || (main[0] != "number" && main[0] != "integer") {
        return None;
    }
    let n = at.get("minItems").and_then(Value::as_u64)?;
    (Some(n) == at.get("maxItems").and_then(Value::as_u64) && (2..=4).contains(&n)).then_some(n as usize)
}

/// The built-in widget of a field, by its schema: `x-widget` names one where the schema fits it;
/// without it a list of two to four numbers is a vector and a string of `format: color` a color.
pub fn widget_of(at: &Value, root: &Value) -> Option<SchemaWidget> {
    let (main, _) = types(at);
    let one = (main.len() == 1).then(|| main[0].as_str());
    let fits = |w: SchemaWidget| match w {
        SchemaWidget::Vector => one == Some("array") && vector_length(at, root).is_some(),
        SchemaWidget::Slider => {
            matches!(one, Some("number") | Some("integer"))
                && at.get("minimum").is_some()
                && at.get("maximum").is_some()
        }
        _ => one == Some("string") && at.get("enum").is_none(),
    };
    if let Some(asked) = at.get("x-widget") {
        let w = match asked.as_str() {
            Some("vector") => SchemaWidget::Vector,
            Some("color") => SchemaWidget::Color,
            Some("slider") => SchemaWidget::Slider,
            Some("reference") => SchemaWidget::Reference,
            _ => return None,
        };
        return fits(w).then_some(w);
    }
    if fits(SchemaWidget::Vector) {
        return Some(SchemaWidget::Vector);
    }
    (at.get("format").and_then(Value::as_str) == Some("color") && fits(SchemaWidget::Color))
        .then_some(SchemaWidget::Color)
}

/// The kinds a reference takes, from `x-accept` (one kind or a list); none for every kind.
pub fn accept_of(at: &Value) -> Option<Vec<String>> {
    match at.get("x-accept")? {
        Value::String(k) => Some(vec![k.clone()]),
        Value::Array(a) => Some(a.iter().filter_map(|k| k.as_str().map(String::from)).collect()),
        _ => None,
    }
}

/// A field's label: its title, else its key in mono; the key as a hint beside a title that does
/// not already say it.
pub fn label_of(at: &Value, name: &str) -> (String, bool, Option<String>) {
    match at.get("title").and_then(Value::as_str) {
        None => (name.to_string(), true, None),
        Some(title) => {
            let plain = |t: &str| {
                t.to_lowercase()
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .collect::<String>()
            };
            let hint = (plain(title) != plain(name)).then(|| name.to_string());
            (title.to_string(), false, hint)
        }
    }
}

/// The properties of an object schema in the schema's order, each with whether it is required.
pub fn properties(at: &Value) -> Vec<(String, Value, bool)> {
    let required: Vec<&str> = at
        .get("required")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    at.get("properties")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(k, v)| (k.clone(), v.clone(), required.contains(&k.as_str())))
                .collect()
        })
        .unwrap_or_default()
}

/// The choice that leaves an enum unset, if it has one: `Default ({value})` for a field with a
/// default that is not required, `None` for one that may be null or has no default.
pub fn unset_choice(at: &Value, required: bool, none: &str, use_default: &str) -> Option<String> {
    let fallback = at.get("default").filter(|d| !d.is_null());
    if let Some(d) = fallback
        && !required
    {
        let shown = d.as_str().map_or_else(|| literal(d), String::from);
        return Some(use_default.replace("{value}", &shown));
    }
    let (_, nullable) = types(at);
    (nullable || fallback.is_none()).then(|| none.to_string())
}

/// The value a form starts from: each property's default, nested objects made as they go.
pub fn initial_value(schema: &Value) -> Value {
    fn fill(at: &Value, root: &Value) -> Option<Value> {
        let at = field_schema(at, root);
        if at.get("properties").is_some() {
            let mut m = Map::new();
            for (k, s, _) in properties(&at) {
                if let Some(v) = fill(&s, root) {
                    m.insert(k, v);
                }
            }
            return Some(Value::Object(m));
        }
        at.get("default").cloned()
    }
    fill(schema, schema).unwrap_or(Value::Object(Map::new()))
}
