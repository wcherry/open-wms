//! Generated API clients (agent_docs/design.md §15.8): TypeScript types for the web app and Dart
//! models for the mobile app, from the schemas of the OpenAPI document.
//!
//! `cargo run -- --generate-clients` rewrites both files; the test `generated_clients_are_current`
//! fails when they are out of date, so a DTO change can't silently break a client.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde_json::Value;
use utoipa::OpenApi;

pub const TS_PATH: &str = "client/frontend/src/api-types.ts";
pub const DART_PATH: &str = "client/mobile/lib/api_models.dart";

const HEADER: &str = "Generated from the OpenAPI document by `cargo run -- --generate-clients` (src/codegen.rs). Do not edit.";

pub fn spec() -> Value {
    serde_json::to_value(crate::swagger::ApiDoc::openapi()).expect("the OpenAPI document serializes")
}

fn schemas(spec: &Value) -> BTreeMap<String, Value> {
    let raw: BTreeMap<String, Value> =
        spec["components"]["schemas"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
    raw.iter().map(|(k, v)| (k.clone(), merge_all_of(v, &raw, 0))).collect()
}

/// A schema made of several parts (`allOf`, how utoipa writes `#[serde(flatten)]`) as one object
/// with every part's properties, so the clients get one type with all the fields.
fn merge_all_of(schema: &Value, all: &BTreeMap<String, Value>, depth: usize) -> Value {
    let Some(parts) = schema["allOf"].as_array().filter(|a| a.len() > 1) else { return schema.clone() };
    let mut properties = serde_json::Map::new();
    let mut required: Vec<Value> = vec![];
    for part in parts {
        let part = match ref_name(part).and_then(|n| all.get(n)) {
            Some(target) if depth < 8 => merge_all_of(target, all, depth + 1),
            Some(_) => continue,
            None => part.clone(),
        };
        if let Some(p) = part["properties"].as_object() {
            properties.extend(p.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        if let Some(r) = part["required"].as_array() {
            required.extend(r.iter().filter(|v| !required.contains(v)).cloned().collect::<Vec<_>>());
        }
    }
    let mut merged = serde_json::json!({"type": "object", "properties": properties, "required": required});
    if let Some(d) = schema.get("description") {
        merged["description"] = d.clone();
    }
    merged
}

fn ref_name(schema: &Value) -> Option<&str> {
    schema["$ref"].as_str().and_then(|r| r.rsplit('/').next())
}

/// The schema's types without "null", and whether null is allowed.
fn types(schema: &Value) -> (Vec<String>, bool) {
    match &schema["type"] {
        Value::String(t) => (vec![t.clone()], false),
        Value::Array(ts) => {
            let names: Vec<String> = ts.iter().filter_map(|t| t.as_str()).map(String::from).collect();
            let nullable = names.iter().any(|t| t == "null");
            (names.into_iter().filter(|t| t != "null").collect(), nullable)
        }
        _ => (vec![], false),
    }
}

/// A oneOf of one schema and null (how utoipa writes an optional `$ref`).
fn nullable_one_of(schema: &Value) -> Option<&Value> {
    let options = schema["oneOf"].as_array()?;
    let non_null: Vec<&Value> = options.iter().filter(|o| o["type"] != "null").collect();
    (options.len() == 2 && non_null.len() == 1).then(|| non_null[0])
}

fn single_all_of(schema: &Value) -> Option<&Value> {
    schema["allOf"].as_array().filter(|a| a.len() == 1).map(|a| &a[0])
}

fn doc_lines(description: Option<&str>, indent: &str, prefix: &str) -> String {
    match description {
        Some(d) if !d.trim().is_empty() => d.lines().map(|l| format!("{indent}{prefix} {}\n", l.trim_end()).replace(" \n", "\n")).collect(),
        _ => String::new(),
    }
}

// ------------------------------------------------------------------------------ TypeScript

fn ts_type(schema: &Value) -> String {
    if let Some(name) = ref_name(schema) {
        return name.to_string();
    }
    if let Some(inner) = nullable_one_of(schema) {
        return format!("{} | null", ts_type(inner));
    }
    if let Some(inner) = single_all_of(schema) {
        return ts_type(inner);
    }
    if let Some(options) = schema["oneOf"].as_array() {
        return options.iter().map(ts_type).collect::<Vec<_>>().join(" | ");
    }
    let (names, nullable) = types(schema);
    let base = match names.first().map(String::as_str) {
        Some("string") => match schema["enum"].as_array() {
            Some(values) => values.iter().filter_map(|v| v.as_str()).map(|v| format!("'{v}'")).collect::<Vec<_>>().join(" | "),
            None => "string".to_string(),
        },
        Some("integer") | Some("number") => "number".to_string(),
        Some("boolean") => "boolean".to_string(),
        Some("array") => {
            let item = ts_type(&schema["items"]);
            if item.contains(' ') { format!("({item})[]") } else { format!("{item}[]") }
        }
        Some("null") => "null".to_string(),
        _ => "Record<string, unknown>".to_string(),
    };
    if nullable { format!("{base} | null") } else { base }
}

pub fn typescript(spec: &Value) -> String {
    let mut out = format!("// {HEADER}\n/* eslint-disable */\n");
    for (name, schema) in schemas(spec) {
        out.push('\n');
        out.push_str(&doc_lines(schema["description"].as_str(), "", "//"));
        match schema["properties"].as_object() {
            Some(props) => {
                let required: Vec<&str> = schema["required"].as_array().map(|r| r.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
                writeln!(out, "export interface {name} {{").unwrap();
                let props: BTreeMap<_, _> = props.iter().collect();
                for (prop, prop_schema) in props {
                    out.push_str(&doc_lines(prop_schema["description"].as_str(), "  ", "//"));
                    let optional = if required.contains(&prop.as_str()) { "" } else { "?" };
                    writeln!(out, "  {prop}{optional}: {};", ts_type(prop_schema)).unwrap();
                }
                out.push_str("}\n");
            }
            None => writeln!(out, "export type {name} = {};", ts_type(&schema)).unwrap(),
        }
    }
    out
}

// ------------------------------------------------------------------------------ Dart

const DART_RESERVED: &[&str] = &[
    "assert", "break", "case", "catch", "class", "const", "continue", "default", "do", "else", "enum", "extends", "false", "final",
    "finally", "for", "if", "in", "is", "new", "null", "rethrow", "return", "super", "switch", "this", "throw", "true", "try", "var",
    "void", "while", "with",
];

fn dart_field(name: &str) -> String {
    if DART_RESERVED.contains(&name) { format!("{name}_") } else { name.to_string() }
}

fn dart_const(value: &str) -> String {
    let mut out = String::new();
    for (i, part) in value.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()).enumerate() {
        let lower = part.to_ascii_lowercase();
        if i == 0 {
            out.push_str(&lower);
        } else {
            out.push_str(&lower[..1].to_ascii_uppercase());
            out.push_str(&lower[1..]);
        }
    }
    dart_field(&out)
}

/// What a schema is in Dart.
enum DartType {
    Int,
    Double,
    Bool,
    String,
    DateTime,
    Model(String),
    List(Box<DartType>),
    Dynamic,
}

fn dart_type(schema: &Value, all: &BTreeMap<String, Value>) -> (DartType, bool) {
    if let Some(name) = ref_name(schema) {
        // A string enum is a String in Dart (with constants in a class of its own).
        let is_object = all.get(name).is_some_and(|s| s["properties"].is_object());
        return (if is_object { DartType::Model(name.to_string()) } else { DartType::String }, false);
    }
    if let Some(inner) = nullable_one_of(schema) {
        return (dart_type(inner, all).0, true);
    }
    if let Some(inner) = single_all_of(schema) {
        return dart_type(inner, all);
    }
    let (names, nullable) = types(schema);
    let t = match names.first().map(String::as_str) {
        Some("string") if schema["format"] == "date-time" => DartType::DateTime,
        Some("string") => DartType::String,
        Some("integer") => DartType::Int,
        Some("number") => DartType::Double,
        Some("boolean") => DartType::Bool,
        Some("array") => DartType::List(Box::new(dart_type(&schema["items"], all).0)),
        _ => DartType::Dynamic,
    };
    (t, nullable)
}

fn dart_name(t: &DartType) -> String {
    match t {
        DartType::Int => "int".into(),
        DartType::Double => "double".into(),
        DartType::Bool => "bool".into(),
        DartType::String => "String".into(),
        DartType::DateTime => "DateTime".into(),
        DartType::Model(n) => n.clone(),
        DartType::List(t) => format!("List<{}>", dart_name(t)),
        DartType::Dynamic => "dynamic".into(),
    }
}

/// Converts a non-null JSON value `v` to the type.
fn dart_from(t: &DartType, v: &str) -> String {
    match t {
        DartType::Int => format!("({v} as num).toInt()"),
        DartType::Double => format!("({v} as num).toDouble()"),
        DartType::Bool => format!("{v} as bool"),
        DartType::String => format!("{v} as String"),
        DartType::DateTime => format!("DateTime.parse({v} as String)"),
        DartType::Model(n) => format!("{n}.fromJson({v} as Map<String, dynamic>)"),
        DartType::List(t) => format!("({v} as List<dynamic>).map((e) => {}).toList()", dart_from(t, "e")),
        DartType::Dynamic => v.to_string(),
    }
}

fn dart_to(t: &DartType, v: &str, nullable: bool) -> String {
    let q = if nullable { "?" } else { "" };
    match t {
        DartType::DateTime => format!("{v}{q}.toUtc().toIso8601String()"),
        DartType::Model(_) => format!("{v}{q}.toJson()"),
        DartType::List(inner) => match inner.as_ref() {
            DartType::Model(_) | DartType::DateTime => format!("{v}{q}.map((e) => {}).toList()", dart_to(inner, "e", false)),
            _ => v.to_string(),
        },
        _ => v.to_string(),
    }
}

pub fn dart(spec: &Value) -> String {
    let all = schemas(spec);
    let mut out = format!("// {HEADER}\n// ignore_for_file: constant_identifier_names, non_constant_identifier_names\n");
    for (name, schema) in &all {
        out.push('\n');
        out.push_str(&doc_lines(schema["description"].as_str(), "", "///"));
        let Some(props) = schema["properties"].as_object() else {
            // A string enum: its values as constants.
            writeln!(out, "abstract final class {name} {{").unwrap();
            let values: Vec<&str> = schema["enum"].as_array().map(|v| v.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
            for v in &values {
                writeln!(out, "  static const {} = '{v}';", dart_const(v)).unwrap();
            }
            writeln!(out, "  static const values = <String>[{}];", values.iter().map(|v| dart_const(v)).collect::<Vec<_>>().join(", ")).unwrap();
            out.push_str("}\n");
            continue;
        };
        let required: Vec<&str> = schema["required"].as_array().map(|r| r.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
        let props: BTreeMap<_, _> = props.iter().collect();
        let fields: Vec<(String, String, DartType, bool, Option<&str>)> = props
            .iter()
            .map(|(json, s)| {
                let (t, nullable) = dart_type(s, &all);
                let nullable = nullable || !required.contains(&json.as_str()) || matches!(t, DartType::Dynamic);
                (json.to_string(), dart_field(json), t, nullable, s["description"].as_str())
            })
            .collect();

        writeln!(out, "class {name} {{").unwrap();
        for (_, field, t, nullable, description) in &fields {
            out.push_str(&doc_lines(*description, "  ", "///"));
            let q = if *nullable && !matches!(t, DartType::Dynamic) { "?" } else { "" };
            writeln!(out, "  final {}{q} {field};", dart_name(t)).unwrap();
        }
        if fields.is_empty() {
            writeln!(out, "\n  const {name}();").unwrap();
        } else {
            writeln!(out, "\n  const {name}({{").unwrap();
            for (_, field, _, nullable, _) in &fields {
                writeln!(out, "    {}this.{field},", if *nullable { "" } else { "required " }).unwrap();
            }
            out.push_str("  });\n");
        }
        writeln!(out, "\n  factory {name}.fromJson(Map<String, dynamic> json) => {name}(").unwrap();
        for (json, field, t, nullable, _) in &fields {
            let value = format!("json['{json}']");
            let conv = if *nullable && !matches!(t, DartType::Dynamic) {
                format!("{value} == null ? null : {}", dart_from(t, &value))
            } else {
                dart_from(t, &value)
            };
            writeln!(out, "        {field}: {conv},").unwrap();
        }
        out.push_str("      );\n");
        // A null field is left out: the server reads a missing field as null.
        out.push_str("\n  Map<String, dynamic> toJson() => {\n");
        for (json, field, t, nullable, _) in &fields {
            let optional = *nullable && !matches!(t, DartType::Dynamic);
            let guard = if *nullable { format!("if ({field} != null) ") } else { String::new() };
            writeln!(out, "        {guard}'{json}': {},", dart_to(t, field, optional)).unwrap();
        }
        out.push_str("      };\n}\n");
    }
    out
}

/// Writes both clients under `root` (the repository).
pub fn write_clients(root: &std::path::Path) -> std::io::Result<()> {
    let spec = spec();
    std::fs::write(root.join(TS_PATH), typescript(&spec))?;
    std::fs::write(root.join(DART_PATH), dart(&spec))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_clients_are_current() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let spec = spec();
        for (path, generated) in [(TS_PATH, typescript(&spec)), (DART_PATH, dart(&spec))] {
            let on_disk = std::fs::read_to_string(root.join(path)).unwrap_or_default();
            assert!(on_disk == generated, "{path} is out of date: run `cargo run -- --generate-clients`");
        }
    }

    #[test]
    fn types_map_to_typescript_and_dart() {
        let spec = serde_json::json!({"components": {"schemas": {
            "Kind": {"type": "string", "enum": ["A_B", "C"]},
            "Thing": {"type": "object", "required": ["id", "tags"], "properties": {
                "id": {"type": "integer"}, "at": {"type": ["string", "null"], "format": "date-time"},
                "tags": {"type": "array", "items": {"type": "string"}}, "kind": {"$ref": "#/components/schemas/Kind"},
            }},
        }}});
        let ts = typescript(&spec);
        assert!(ts.contains("export type Kind = 'A_B' | 'C';"), "{ts}");
        assert!(ts.contains("  at?: string | null;\n  id: number;\n  kind?: Kind;\n  tags: string[];"), "{ts}");
        let dart = dart(&spec);
        assert!(dart.contains("static const aB = 'A_B';"), "{dart}");
        assert!(dart.contains("final DateTime? at;") && dart.contains("required this.id,"), "{dart}");
        assert!(dart.contains("at: json['at'] == null ? null : DateTime.parse(json['at'] as String),"), "{dart}");
    }
}
