//! The JSON Schema 2020-12 meta-schema, which a document naming the dialect is checked against
//! where the app finds no schema for the address (parts/code-editor's `resolveSchema`).
//!
//! It is the contract's `vendor/json-schema-2020-12.json`, fetched into `tokens/` by `make tokens`
//! at the pinned sokkel-design commit with the tokens (proposal c96, item 4): sokkel-ui's
//! `JSON_SCHEMA_2020_12` written out as JSON, the meta-schema from json-schema.org and its seven
//! vocabulary meta-schemas, as ajv carries them, merged into one object whose references stay
//! inside it, `true` written `{}`, the copy every renderer's checker is held to. Copyright (c) 2022
//! JSON Schema Specification Authors, under the BSD 3-Clause License (THIRD_PARTY_NOTICES.md).

use serde_json::Value;
use std::sync::LazyLock;

/// The JSON Schema 2020-12 dialect's address, as a document names it in `$schema`.
pub const JSON_SCHEMA_2020_12_ID: &str = "https://json-schema.org/draft/2020-12/schema";

static META: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../tokens/json-schema-2020-12.json")).expect("the 2020-12 meta-schema reads")
});

/// The JSON Schema 2020-12 meta-schema as one self-contained schema (sokkel-ui's
/// `JSON_SCHEMA_2020_12`): every vocabulary's keywords in its `properties`, each subschema reached
/// by `$dynamicRef: "#meta"` back at the root, the shared parts in `$defs`. Given as a
/// [`CodeEditor`](super::CodeEditor)'s `schema`, a JSON Schema being written is checked by it and
/// completes its keywords; a document naming [`JSON_SCHEMA_2020_12_ID`] is checked by it where
/// the app answers none.
pub fn json_schema_2020_12() -> &'static Value {
    &META
}

/// Whether an address names the 2020-12 dialect (a trailing `#` read past, as the web reads it).
pub(super) fn names_2020_12(address: &str) -> bool {
    address.strip_suffix('#').unwrap_or(address) == JSON_SCHEMA_2020_12_ID
}
