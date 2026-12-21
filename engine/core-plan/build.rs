//! The plan schema owns row names and header presence. The kernel schema owns
//! the ordinals inside node and binding rows. Only their names enter this crate.
use exact_schema::{NodeType, PropId, StyleId, SCHEMA_DIGEST};
use serde_json::Value;
use std::{env, fmt::Write, fs, path::PathBuf};

#[path = "src/paint_field.rs"]
mod paint_field;

macro_rules! admission {
    (
        lowered { $($prop:ident => $rule:expr,)* }
        refused { $($no:ident,)* }
        native_readers { $(($bit:literal, [$($reader:ident),*]),)* }
        scene_readers { $(($scene_bit:literal, [$($scene_reader:ident),*]),)* }
        native_tables { $($shown:ident,)* }
        scene_nodes { $($node:ident => $kind:ident,)* }
        constructs { $(($key:literal, $lower:expr),)* }
        unread { $($unread:ident,)* }
        plain_text_none { $($none:ident $(=> uikit($uikit_node:ident))?,)* }
        guards { $(($guarded:ident, $call:ident),)* }
        lists { $(($list:literal, $list_rule:expr),)* }
        mutation_work { $($mutation:literal,)* }
        native { $($native:literal,)* }
        appkit_selection { $($selection:literal,)* }
        field_events { $($field:literal,)* }
    ) => {
        fn admission(image_nodes: bool, native: bool, field_events: bool, metadata: bool) -> String {
            let mut out = String::from("pub(crate) const SUPPORT: &[(&str, Lower)] = &[\n");
            let mut keys = Vec::new();
            let mut emit = |key: &str, rule: &str| {
                keys.push(key.to_owned());
                writeln!(out, "({key:?}, {rule}),").unwrap();
            };
            // A property with no row of its own is carried as a column of the schema's
            // kind for it: its ordinal and kind, in ordinal order.
            let mut carried = std::collections::BTreeMap::new();
            let no_std = env::var_os("CARGO_CFG_EXACT_CORE_NO_STD").is_some();
            for prop in PropId::ALL {
                if prop == PropId::ImageSource && !image_nodes {continue;}
                let rule = match prop {
                    $(PropId::$prop => stringify!($rule),)*
                    PropId::NavigationDetent | PropId::NavigationGrabber if no_std => continue,
                    p if [$(PropId::$no),*].contains(&p) => continue,
                    p if native && [$(PropId::$shown),*].contains(&p) => continue,
                    $($(PropId::$scene_reader if native && !metadata => continue,)*)*
                    // The kernel's table of attribute lengths: a value outside a
                    // property's grammar is unset by the current engine. Coordinate
                    // endpoints (`x1`/`y1`/`x2`/`y2`) are carried as columns so inline
                    // `<svg><line>` shapes admit and bake cleanly without layout boxes.
                    p if p.svg_attribute_length_spec().is_some()
                        && !matches!(p, PropId::X1 | PropId::Y1 | PropId::X2 | PropId::Y2) =>
                    {
                        continue;
                    }
                    p => {
                        carried.insert(p as u16, p.kind() as u8);
                        continue;
                    }
                };
                emit(&format!("prop.{}", prop.name()), rule);
            }
            let vectors = env::var_os("CARGO_CFG_EXACT_CORE_PRODUCT").is_none()
                || env::var_os("CARGO_CFG_EXACT_VECTORS").is_some();
            let field = if vectors {
                paint_field::field::<true>
            } else {
                paint_field::field::<false>
            };
            for id in StyleId::ALL {
                let name = id.name();
                let text = match id {
                    StyleId::LineHeight => Some("LINE_HEIGHT"),
                    StyleId::FontStyle => Some("FONT_STYLE"),
                    StyleId::FontVariantNumeric => Some("FONT_VARIANT_NUMERIC"),
                    StyleId::FontFamily => Some("FONT_FAMILY"),
                    _ => None,
                };
                if let Some(prop) = text {
                    emit(&format!("style.{name}"), &format!("Style(P::{prop})"));
                } else if field(name).is_some() {
                    emit(&format!("style.{name}"), &format!("Paint({})", id as u16));
                }
            }
            let geometry = env::var_os("CARGO_CFG_EXACT_CORE_PRODUCT").is_none()
                || env::var_os("CARGO_CFG_EXACT_GEOMETRY_OBSERVERS").is_some();
            $(if (geometry || !matches!($key, "handlers.event.resize" | "handlers.event.intersect"))
                && (image_nodes || $key != "node.Image")
                && (vectors || $key != "style.transform") {
                emit($key, stringify!($lower));
            })*
            if native { $(emit($native, "Metadata");)* }
            if metadata || !native {
                $(emit(&format!("node.{}", NodeType::$node.name()), concat!("Node(LayoutKind::", stringify!($kind), ")"));)*
            }
            if field_events { $(emit($field, "Metadata");)* }
            out.push_str("];\n");
            binding_index(&mut out, &keys, "prop", &PropId::ALL.map(|v| (v as u16, v.name())));
            binding_index(&mut out, &keys, "style", &StyleId::ALL.map(|v| (v as u16, v.name())));
            binding_index(&mut out, &keys, "node", &NodeType::ALL.map(|v| (v as u16, v.name())));
            writeln!(out, "pub(crate) const VISIBILITY_ID: u16 = {};\npub(crate) const VISIBILITY_KEY: &str = \"style.{}\";",
                HIDDEN_TEXT_STYLE as u16, HIDDEN_TEXT_STYLE.name()).unwrap();
            out.push_str("#[cfg(exact_native)] pub(crate) fn native_reader(prop: u16) -> u8 { match prop {\n");
            if native {
                $($(writeln!(out, "{} => {},", PropId::$reader as u16, $bit).unwrap();)*)*
            }
            if metadata {
                $($(writeln!(out, "{} => {},", PropId::$scene_reader as u16, $scene_bit).unwrap();)*)*
            }
            out.push_str("_ => 0, } }\n");
            out.push_str("pub(crate) fn native_reader_for(prop: u16, metadata: bool) -> u8 { match prop {\n");
            $($(writeln!(out, "{} => {},", PropId::$reader as u16, $bit).unwrap();)*)*
            $($(writeln!(out, "{} if metadata => {},", PropId::$scene_reader as u16, $scene_bit).unwrap();)*)*
            out.push_str("_ => 0, } }\n");
            writeln!(out, "pub const DELIVERY_CHECK: &str = {DELIVERY_CHECK:?};\npub const DELIVERY_CHECK_KEY: &str = \"command.{DELIVERY_CHECK}\";").unwrap();
            writeln!(out, "pub const PAGE_ZOOM_COMMAND: &str = {PAGE_ZOOM_COMMAND:?};").unwrap();
            writeln!(out, "pub(crate) const ROOT_FONT_COMMAND: &str = {ROOT_FONT_COMMAND:?};\npub(crate) const ROOT_FONT_KEY: &str = \"command.{ROOT_FONT_COMMAND}\";").unwrap();
            writeln!(out, "pub(crate) const APPKIT_WHEEL_EVENTS: &[&str] = &{APPKIT_WHEEL_EVENTS:?};").unwrap();
            out.push_str("pub(crate) const LIST_SUPPORT: &[(&str, Lower)] = &[\n");
            $(writeln!(out, "({:?}, {}),", $list, stringify!($list_rule)).unwrap();)*
            out.push_str("];\n");
            out.push_str("pub(crate) const MUTATION_WORK: &[&str] = &[\n");
            $(writeln!(out, "{:?},", $mutation).unwrap();)*
            out.push_str("];\n");
            out.push_str("pub(crate) const CARRIED: &[(u16, u8)] = &[\n");
            for (id, kind) in carried {
                writeln!(out, "({id}, {kind}),").unwrap();
            }
            out.push_str("];\n");
            writeln!(out, "pub(crate) const APPKIT_SELECTION: &[&str] = &{:?};", &[$($selection),*]).unwrap();
            unread(&mut out, &[$(StyleId::$unread),*], &[$(StyleId::$none),*]);
            out.push_str("pub(crate) fn uikit_none(node: u8, style: u16) -> bool { match style {\n");
            $($(writeln!(out, "{} => node == {},", StyleId::$none as u16, NodeType::$uikit_node as u8).unwrap();)?)*
            out.push_str("_ => false, } }\n");
            out.push_str("pub(crate) const GUARD_CALLS: &[(u16, exact_plan::Stdlib)] = &[\n");
            $(writeln!(out, "({}, exact_plan::Stdlib::{}),", StyleId::$guarded as u16, stringify!($call)).unwrap();)*
            out.push_str("];\n");
            out
        }
    };
}
include!("tables/admission.in");

// Keep the admission table authoritative. A hole or an unlinked row indexes past its end.
fn binding_index(out: &mut String, keys: &[String], kind: &str, rows: &[(u16, &str)]) {
    let missing = keys.len();
    let len = rows.iter().map(|r| usize::from(r.0) + 1).max().unwrap_or(0);
    let mut index = vec![missing; len];
    for &(id, name) in rows {
        let key = format!("{kind}.{name}");
        index[id as usize] = keys.iter().position(|k| k == &key).unwrap_or(missing);
    }
    let table = kind.to_uppercase();
    writeln!(out, "const {table}_RULES: &[u16] = &{index:?};").unwrap();
}

fn main() {
    println!("cargo:rustc-check-cfg=cfg(exact_literal_timers)");
    println!("cargo:rerun-if-changed=tables/admission.in");
    println!("cargo:rerun-if-changed=src/paint_field.rs");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let schema = "../../plan/tables/format.json";
    println!("cargo:rerun-if-changed={schema}");
    let mut format: Value = serde_json::from_slice(&fs::read(schema).unwrap()).unwrap();
    assert_eq!(format["formatVersion"], 7);
    let mut out = format!("pub const KERNEL_DIGEST: u64 = {SCHEMA_DIGEST};\n");
    // Only names are needed at admission. The links already carry each column's values.
    let bases: Vec<_> = exact_schema::SCALE.iter().map(|row| row.name).collect();
    writeln!(out, "pub const BASE_LENGTHS: &[&str] = &{bases:?};").unwrap();
    let nodes = NodeType::ALL.map(|v| (v as u16, v.name()));
    names(&mut out, "NODES", nodes);
    let scene = "../../scene/tables/scene.json";
    println!("cargo:rerun-if-changed={scene}");
    let table: Value = serde_json::from_slice(&fs::read(scene).unwrap()).unwrap();
    let heading = rows(&table["tables"])
        .find(|r| r["name"] == "Heading")
        .unwrap();
    let level = rows(&heading["fields"]).find(|f| f[0] == "level").unwrap();
    let bounds = &level[2];
    writeln!(out, "pub const HEADING_LEVEL: [u32; 2] = {bounds};").unwrap();
    println!("cargo:rustc-check-cfg=cfg(exact_delivery_check)");
    println!("cargo:rustc-check-cfg=cfg(exact_selection_events)");
    println!("cargo:rustc-check-cfg=cfg(exact_geometry_observers)");
    println!("cargo:rustc-check-cfg=cfg(exact_button_metrics)");
    println!("cargo:rustc-check-cfg=cfg(exact_core_product)");
    println!("cargo:rustc-check-cfg=cfg(exact_text_root)");
    println!("cargo:rustc-check-cfg=cfg(exact_native)");
    println!("cargo:rustc-check-cfg=cfg(exact_scene_admission)");
    let native = env::var_os("CARGO_CFG_EXACT_NATIVE").is_some();
    let metadata = native && env::var_os("CARGO_CFG_EXACT_SCENE_ADMISSION").is_some();
    let field_events = native && env::var_os("CARGO_CFG_EXACT_CANVAS_FIELD_EVENTS").is_some();
    let images = env::var_os("CARGO_CFG_EXACT_CANVAS_IMAGES").is_some();
    let vectors = env::var_os("CARGO_CFG_EXACT_VECTORS").is_some();
    let image_nodes =
        images && (!vectors || env::var_os("CARGO_CFG_EXACT_VECTOR_IMAGES").is_some());
    fs::write(
        output.join("admission.rs"),
        admission(image_nodes, native, field_events, metadata),
    )
    .unwrap();
    writeln!(out, "pub const IMAGE_NODES: bool = {image_nodes};").unwrap();
    let keyboards: Vec<_> = rows(&table["field_traits"]["keyboard"])
        .flat_map(|row| row[0].as_str().unwrap().split_ascii_whitespace())
        .collect();
    writeln!(out, "pub const KEYBOARDS: &[&str] = &{keyboards:?};").unwrap();
    out.push_str("pub const ROLES: &[(&str, u32)] = &[");
    for (i, role) in rows(&table["roles"]).enumerate() {
        for token in
            std::iter::once(&role["name"]).chain(role["aliases"].as_array().into_iter().flatten())
        {
            writeln!(out, "({:?}, {i}),", token.as_str().unwrap()).unwrap();
        }
    }
    out.push_str("];\n");
    // The scene's accessibility states a property authors: the property's ordinal, the
    // state's bit, and the word a string property holds for it (a boolean property holds
    // the state when it is true and the word is empty, or when it is false and the word is "false").
    out.push_str("pub const STATES: &[(u16, u32, &str)] = &[\n");
    for (bit, state) in rows(&table["states"]).enumerate() {
        let Some(prop) = state["prop"].as_str() else {
            continue;
        };
        if state["feature"] == "mac_table" && env::var_os("CARGO_CFG_EXACT_MAC_TABLE").is_none() {
            continue;
        }
        let id = PropId::ALL.into_iter().find(|p| p.name() == prop);
        let id = id.expect("a state's property is in the kernel schema") as u16;
        let word = state["word"].as_str().unwrap_or_default();
        writeln!(out, "({id}, {}, {word:?}),", 1u32 << bit).unwrap();
    }
    out.push_str("];\n");
    // The two properties a host reads as a node's flags.
    writeln!(
        out,
        "pub const FLAGS: [u16; 2] = [{}, {}];",
        PropId::Focusable as u16,
        PropId::Disabled as u16,
    )
    .unwrap();
    // The valued state's bit, and the properties a range's value is read from: ARIA's
    // current value, minimum and maximum.
    let valued = rows(&table["states"]).position(|state| state["name"] == "valued");
    writeln!(
        out,
        "pub const VALUED: u32 = {};\npub const RANGE: [u16; 3] = [{}, {}, {}];",
        1u32 << valued.expect("the scene has a valued state"),
        PropId::AccessibilityValueNow as u16,
        PropId::AccessibilityValueMin as u16,
        PropId::AccessibilityValueMax as u16,
    )
    .unwrap();
    names(&mut out, "PROPS", PropId::ALL.map(|v| (v as u16, v.name())));
    names(
        &mut out,
        "STYLES",
        StyleId::ALL.map(|v| (v as u16, v.name())),
    );
    let tables = format["tables"].as_array_mut().unwrap();
    if env::var_os("CARGO_CFG_EXACT_LITERAL_TIMERS").is_some() {
        tables.retain(|t| t["timer_extension"] != true);
    }
    writeln!(
        out,
        "pub fn section_counts(p: &Plan) -> [(&'static str, usize); {}] {{ [",
        tables.len() + 3
    )
    .unwrap();
    let mut page_tables = Vec::new();
    for row in tables.iter() {
        let name = row["name"].as_str().unwrap();
        let key = format!("table.{name}");
        writeln!(out, "({key:?}, p.{name}.len()),").unwrap();
        if row["paginated_extension"] == true {
            page_tables.push(key);
        }
    }
    for key in ["strings", "code", "data"] {
        writeln!(out, "(\"pool.{key}\", p.{key}.len()),").unwrap();
    }
    out.push_str("] }\n");
    writeln!(out, "pub const PAGE_TABLES: &[&str] = &{page_tables:?};").unwrap();
    out.push_str("pub fn header(p: &Plan, visit: &mut dyn FnMut(&str)) {\n");
    for field in rows(&format["header"]) {
        let key = field["name"].as_str().unwrap();
        let active = match field["codec"].as_str().unwrap() {
            "string" => format!("!p.{key}.is_empty()"),
            opt if opt.starts_with("opt:") => format!("p.{key}.is_some()"),
            unknown => panic!("declare header presence for {unknown}"),
        };
        writeln!(out, "if {active} {{visit(\"header.{key}\");}}").unwrap();
    }
    out.push_str("}\n");
    let mut module_features = String::new();
    out.push_str("pub fn features(p: &Plan, visit: &mut dyn FnMut(&str, &str)) {\n");
    for row in rows(&format["tables"]) {
        let table = row["name"].as_str().unwrap();
        let mut body = String::new();
        for field in rows(&row["fields"]) {
            let key = field["name"].as_str().unwrap();
            let codec = field["codec"].as_str().unwrap();
            let label = format!("{table}.{key}");
            if codec.starts_with("enum:") && !matches!(table, "bindings" | "stack_members") {
                writeln!(body, "visit(\"{label}.\", r.{key}.name());").unwrap();
            } else if let Some(condition) = semantic_presence(table, key) {
                writeln!(body, "if {condition} {{visit({label:?}, \"\");}}").unwrap();
            } else if matches!(
                table,
                "resources" | "routes" | "timers" | "modules" | "mutations" | "sequences" | "slots"
            ) {
                let condition = match codec {
                    "bool" => format!("r.{key}"),
                    "bytes" | "code" => format!("r.{key}.len != 0"),
                    s if s.starts_with("opt:") => format!("r.{key}.is_some()"),
                    s if s.starts_with("range:") => format!("!r.{key}.is_empty()"),
                    "u16" | "u32" => format!("r.{key} != 0"),
                    "str" if matches!(key, "pages" | "request" | "sync" | "substitute") => {
                        format!("!p.str(r.{key}).is_empty()")
                    }
                    "u8" if key == "wait" => {
                        writeln!(
                            body,
                            "if r.wait != 0 {{visit(\"{label}.\", &r.wait.to_string());}}"
                        )
                        .unwrap();
                        continue;
                    }
                    _ => continue,
                };
                writeln!(body, "if {condition} {{visit({label:?}, \"\");}}").unwrap();
            }
        }
        if table == "modules" {
            module_features = body;
        } else if !body.is_empty() {
            let id = table.to_ascii_uppercase();
            writeln!(out, "if !cfg!(exact_text_root) || exact_plan::input::TEXT_ROOT_TABLES & (1 << exact_plan::table_id::{id}) != 0 {{ for r in p.{table}.iter() {{ {body} }} }}").unwrap();
        }
    }
    out.push_str("}\n");
    writeln!(out, "pub fn module_features(p: &Plan, r: &exact_plan::ModulesRow, visit: &mut dyn FnMut(&str, &str)) {{ {module_features} }}").unwrap();
    fs::write(output.join("catalog.rs"), out).unwrap();
}

/// The style rows with no unit. Each has a selection bit and a function of its own that
/// knows its key, so that a product whose links do not select the row holds none of it
/// and a link map names the row a product does hold. The whole table is the generator's
/// and the dynamic loader's.
fn unread(out: &mut String, web: &[StyleId], text: &[StyleId]) {
    // Web-only styles keep bits 9 and 10. Bits 11 through 25 select other links.
    let rows = [web, text].concat();
    let bit = |at: usize| {
        let shift = if at < web.len() {
            9 + at
        } else {
            26 + at - web.len()
        };
        1u32.checked_shl(shift as u32)
            .expect("a bit per unread row")
    };
    let text_mask = (web.len()..rows.len()).fold(0, |mask, at| mask | bit(at));
    writeln!(out, "pub(crate) const PLAIN_TEXT_NONE: u32 = {text_mask};").unwrap();
    let all = (0..rows.len()).fold(0, |all, at| all | bit(at));
    writeln!(out, "pub(crate) const UNREAD_ROWS: u32 = {all};").unwrap();
    out.push_str("pub(crate) const UNREAD: &[(&str, u16, u32)] = &[\n");
    for (at, id) in rows.iter().enumerate() {
        writeln!(
            out,
            "(\"style.{}\", {}, {}),",
            id.name(),
            *id as u16,
            bit(at)
        )
        .unwrap();
    }
    out.push_str("];\npub(crate) mod unread {\n");
    for id in &rows {
        let name = id.name();
        writeln!(
            out,
            "#[inline(never)] pub(crate) fn {name}(key: &str) -> bool {{ key == \"style.{name}\" }}"
        )
        .unwrap();
    }
    out.push_str("}\n#[inline(always)] pub(crate) fn unread_key<const SELECT: u32>(rows: u32, key: &str) -> bool {\nfalse");
    for (at, id) in rows.iter().enumerate() {
        let (bit, name) = (bit(at), id.name());
        write!(
            out,
            " || (SELECT & {bit} != 0 && rows & {bit} != 0 && unread::{name}(key))"
        )
        .unwrap();
    }
    out.push_str("\n}\n#[inline(always)] pub(crate) fn unread_style<const ROWS: u32>(style: u16) -> bool {\nfalse");
    for (at, id) in rows.iter().enumerate() {
        write!(
            out,
            " || (ROWS & {} != 0 && style == {})",
            bit(at),
            *id as u16
        )
        .unwrap();
    }
    out.push_str("\n}\n");
}

fn rows(value: &Value) -> std::slice::Iter<'_, Value> {
    value.as_array().expect("schema array").iter()
}

fn names(out: &mut String, group: &str, rows: impl IntoIterator<Item = (u16, &'static str)>) {
    let rows: std::collections::BTreeMap<_, _> = rows.into_iter().collect();
    writeln!(out, "pub const {group}: &[(u16, &str)] = &[").unwrap();
    for (id, name) in rows {
        writeln!(out, "({id}, {name:?}),").unwrap();
    }
    out.push_str("];\n");
}

// These options have a presence rule beyond their field's wire codec.
fn semantic_presence(table: &str, key: &str) -> Option<&'static str> {
    Some(match (table, key) {
        ("fetches", "method") => r#"p.str(r.method) != "GET""#,
        ("fetches", "params") => "!r.params.is_empty()",
        ("fetches", "headers") => "!r.headers.is_empty()",
        ("fetches", "body") => "!p.str(r.body).is_empty()",
        ("fetches", "document") => r#"p.str(r.body) == "graphql""#,
        ("fetches", "pointer") => "!p.str(r.pointer).is_empty()",
        ("timers" | "sequences", "gate") => "r.gated",
        ("timers" | "sequences", "key") => "r.keyed",
        _ => return None,
    })
}
