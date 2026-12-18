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

/// `next` put at `path`, objects made on the way; none takes the key out. A list's place is a
/// number: there `next` replaces the item (`null` for none), or is put at the end one past it.
pub fn set_at(value: &mut Value, path: &[String], next: Option<Value>) {
    let Some((last, lead)) = path.split_last() else {
        if let Some(n) = next {
            *value = n;
        }
        return;
    };
    let mut at = value;
    for k in lead {
        let into_list = at.is_array() && k.parse::<usize>().is_ok();
        if into_list {
            let list = at.as_array_mut().expect("a list");
            let n: usize = k.parse().expect("a place");
            while list.len() <= n {
                list.push(Value::Null);
            }
            at = &mut list[n];
            // An unset record takes the name the next key gives it.
            if at.is_null() {
                *at = Value::Object(Map::new());
            }
            continue;
        }
        if !at.is_object() {
            *at = Value::Object(Map::new());
        }
        at = at
            .as_object_mut()
            .expect("an object")
            .entry(k.clone())
            .or_insert_with(|| Value::Object(Map::new()));
    }
    if let (Some(list), Ok(n)) = (at.as_array_mut(), last.parse::<usize>()) {
        while list.len() <= n {
            list.push(Value::Null);
        }
        list[n] = next.unwrap_or(Value::Null);
        return;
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
/// field's own keys kept over it. `#` is the root, and `#name` (a `$ref` or a `$dynamicRef`) the
/// root where it is the anchor of that name (`$anchor` or `$dynamicAnchor`), as a schema that
/// refers back to itself names it (the 2020-12 meta-schema's `$dynamicRef: "#meta"`).
pub fn field_schema(schema: &Value, root: &Value) -> Value {
    let mut at = schema.clone();
    for _ in 0..16 {
        let Some((key, r)) = ["$ref", "$dynamicRef"]
            .into_iter()
            .find_map(|k| at.get(k).and_then(Value::as_str).map(|r| (k, r)))
        else {
            break;
        };
        let target = if r == "#" {
            Some(root.clone())
        } else if let Some(p) = r.strip_prefix("#/") {
            p.split('/').try_fold(root, |v, k| v.get(k)).cloned()
        } else if let Some(name) = r.strip_prefix('#') {
            ["$anchor", "$dynamicAnchor"]
                .iter()
                .any(|a| root.get(*a).and_then(Value::as_str) == Some(name))
                .then(|| root.clone())
        } else {
            None
        };
        let Some(Value::Object(mut base)) = target else {
            break;
        };
        if let Value::Object(own) = &at {
            for (k, v) in own {
                if k != key {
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
    /// A list of objects: a repeated group, each item's fields in a box of its own.
    Records,
    /// A list of scalars: an item per row, each with Move up, Move down and Remove.
    List,
    /// A list of an enum's values: a set of choices, a checkbox each.
    Choices,
    /// An object of any keys whose values are each one scalar: a key and a value per row.
    Map,
    Enum,
    Boolean,
    Number,
    /// A choice of scalar types: one text box, read as the narrowest type it parses as.
    Scalars,
    Text,
    LongText,
    /// Anything else: edited as JSON.
    Json,
}

/// The kind of a field, as sokkel-ui's `kindOf` reads it.
pub fn kind_of(at: &Value, root: &Value) -> Kind {
    let (main, _) = types(at);
    if at.get("properties").is_some() {
        return Kind::Object;
    }
    if main.first().is_some_and(|t| t == "array")
        && let Some(items) = at.get("items")
    {
        let items = field_schema(items, root);
        if items.get("enum").is_some() {
            return Kind::Choices;
        }
        if items.get("properties").is_some() {
            return Kind::Records;
        }
        return match kind_of(&items, root) {
            Kind::Json | Kind::Object | Kind::Map | Kind::Records | Kind::List | Kind::Choices => Kind::Json,
            _ => Kind::List,
        };
    }
    // An object of any keys whose values are each one scalar, such as headers or variables.
    if let Some(extra) = at.get("additionalProperties").filter(|a| a.is_object())
        && (main.is_empty() || main[0] == "object")
    {
        return match kind_of(&field_schema(extra, root), root) {
            Kind::Enum | Kind::Boolean | Kind::Number | Kind::Scalars | Kind::Text => Kind::Map,
            _ => Kind::Json,
        };
    }
    if at.get("enum").is_some() {
        return Kind::Enum;
    }
    if scalar_union(at, root).is_some() {
        return Kind::Scalars;
    }
    if main.len() != 1 {
        return Kind::Json;
    }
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

const SCALARS: [&str; 4] = ["string", "number", "integer", "boolean"];

/// The scalar types a field takes where it takes more than one (`"type": ["string", "integer"]`,
/// or an `anyOf` or `oneOf` of scalars, a branch of set values counting as their types).
pub fn scalar_union(at: &Value, root: &Value) -> Option<Vec<String>> {
    let variants = at.get("anyOf").or_else(|| at.get("oneOf")).and_then(Value::as_array);
    if at.get("enum").is_some() || (variants.is_some() && at.get("type").is_some()) {
        return None;
    }
    let one = [at.clone()];
    let branches: Vec<Value> = match variants {
        Some(v) => v.clone(),
        None => one.to_vec(),
    };
    let mut kinds: Vec<String> = Vec::new();
    for b in &branches {
        let b = field_schema(b, root);
        let values = b
            .get("const")
            .map(|c| vec![c.clone()])
            .or_else(|| b.get("enum").and_then(Value::as_array).cloned());
        let found: Vec<String> = match values {
            Some(vals) => vals
                .iter()
                .filter(|v| !v.is_null())
                .map(|v| match v {
                    Value::String(_) => "string".to_string(),
                    Value::Bool(_) => "boolean".to_string(),
                    Value::Number(_) => "number".to_string(),
                    _ => "object".to_string(),
                })
                .collect(),
            None => types(&b).0,
        };
        for k in found {
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        }
    }
    (kinds.len() > 1 && kinds.iter().all(|k| SCALARS.contains(&k.as_str()))).then_some(kinds)
}

/// Text typed for a field of several scalar types, read as the narrowest it parses as: an integer,
/// then a number, then true or false, else the text itself; none for nothing typed.
pub fn read_scalar(typed: &str, allowed: &[String]) -> Option<Value> {
    let t = typed.trim();
    if t.is_empty() {
        return None;
    }
    let has = |k: &str| allowed.iter().any(|a| a == k);
    let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
    if has("integer")
        && !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit())
        && let Ok(n) = t.trim_start_matches('+').parse::<i64>()
    {
        return Some(Value::from(n));
    }
    if has("number")
        && let Ok(n) = t.parse::<f64>()
        && n.is_finite()
        && !t.contains(['i', 'I', 'n', 'N'])
    {
        return Some(number_value(n, false));
    }
    if has("boolean") && (t == "true" || t == "false") {
        return Some(Value::Bool(t == "true"));
    }
    Some(Value::String(typed.to_string()))
}

/// A scalar written for its text box: a string as itself, the rest as JSON writes them.
pub fn scalar_text(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    }
}

/// What a list's new item holds: its default, else an empty string for a plain string; a
/// number or a choice without a default stays unset (`null`).
pub fn blank_item(items: &Value, root: &Value) -> Value {
    let at = field_schema(items, root);
    if let Some(d) = at.get("default") {
        return d.clone();
    }
    if at.get("properties").is_some() {
        return initial_value_at(&at, root);
    }
    let (main, _) = types(&at);
    if main.len() == 1 && main[0] == "string" && at.get("enum").is_none() && scalar_union(&at, root).is_none() {
        return Value::String(String::new());
    }
    if main.len() == 1 && main[0] == "boolean" && at.get("enum").is_none() {
        return Value::Bool(false);
    }
    Value::Null
}

/// Whether a field takes half a row in the grid: numbers, choices, switches, dates and short text.
pub fn short(at: &Value, kind: Kind) -> bool {
    match kind {
        Kind::Number | Kind::Enum | Kind::Boolean | Kind::Scalars => true,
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
    initial_value_at(schema, schema)
}

/// The value an object schema starts from, read against `root`.
fn initial_value_at(schema: &Value, root: &Value) -> Value {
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
    fill(schema, root).unwrap_or(Value::Object(Map::new()))
}
