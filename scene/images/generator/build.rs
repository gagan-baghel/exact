//! Generates Rust records and host readers from the scene and kernel tables.
use serde_json::Value;
use std::{env, fmt::Write, fs, path::PathBuf};

/// Write to a `String`, which cannot fail.
macro_rules! w {
    ($($t:tt)*) => {
        write!($($t)*).unwrap()
    };
}

/// A table's spelling as a Rust type or variant: each `-`-separated word capitalised
/// (`doc-abstract` is `DocAbstract`).
fn camel(name: &str) -> String {
    let word = |w: &str| {
        let mut c = w.chars();
        c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect::<String>())
    };
    name.split(['-', '_']).map(word).collect()
}

/// A table's spelling as a Swift case: lower case without `-`, quoted, since some (`switch`)
/// are Swift keywords.
fn swift_case(name: &str) -> String {
    format!("`{}`", name.replace('-', "").to_lowercase())
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}

fn s(v: &Value) -> &str {
    v.as_str().or(v["name"].as_str()).unwrap()
}

fn table_bit(index: usize) -> u64 {
    1u64 << index.min(63)
}

/// `f(item)` for each item, each followed by a newline.
fn lines<T>(items: impl IntoIterator<Item = T>, f: impl Fn(T) -> String) -> String {
    items.into_iter().map(|i| f(i) + "\n").collect()
}

/// The stored fields of a declared one: a `str` or a `list` is an offset and a count.
fn stored(field: &Value) -> Vec<(String, &str, usize)> {
    match (s(&field[0]), s(&field[1])) {
        (name, "str" | "list") => {
            ["offset", "count"].map(|p| (format!("{name}_{p}"), "u32", 1)).into()
        }
        (name, ty) => {
            let count = field[2].get("repeat").and_then(Value::as_u64).unwrap_or(1);
            assert!((1..=32).contains(&count));
            vec![(name.to_string(), ty, count as usize)]
        }
    }
}

/// A `#[repr(u32)]` enum in Rust and Swift, read from the table's spelling or a record.
fn enumeration(rust: &mut String, swift: &mut String, name: &str, values: &[Value]) {
    enumeration_with_default(rust, swift, name, values, None);
}

fn enumeration_with_default(
    rust: &mut String,
    swift: &mut String,
    name: &str,
    values: &[Value],
    default: Option<&str>,
) {
    let values: Vec<(usize, &str)> = values.iter().map(s).enumerate().collect();
    enumeration_numbered(rust, swift, name, &values, default);
}

fn enumeration_numbered(
    rust: &mut String,
    swift: &mut String,
    name: &str,
    values: &[(usize, &str)],
    default: Option<&str>,
) {
    let cases = lines(values, |&(i, v)| {
        let attribute = if default == Some(v) { "#[default]\n" } else { "" };
        format!("{attribute}{} = {i},", camel(v))
    });
    // One string of every spelling, read by position: smaller than a match over each.
    let mut spellings = vec![""; values.last().map_or(0, |(wire, _)| wire + 1)];
    for &(wire, spelling) in values {
        assert!(spellings[wire].is_empty(), "{name} repeats wire value {wire}");
        spellings[wire] = spelling;
    }
    let spellings = spellings.join(" ");
    let of = lines(values, |(i, v)| format!("{i} => Some(Self::{}),", camel(v)));
    let derive = "Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize";
    let derive_default = if default.is_some() { ", Default" } else { "" };
    w!(
        rust,
        "#[derive({derive}{derive_default})]\n#[repr(u32)]\npub enum {name} {{\n{cases}}}\nimpl {name} {{\n\
         /// Every spelling, in the order of the values.\npub const SPELLINGS: &'static str = {spellings:?};\n\
         /// The table's spelling, compared ASCII case-insensitively.\npub fn named(name: &str) -> Option<Self> {{ Self::of(crate::spelled(Self::SPELLINGS, name)?) }}\n\
         /// This value's spelling in the table.\npub fn name(self) -> &'static str {{ crate::spelling(Self::SPELLINGS, self as u32) }}\n\
         /// The value a record carries.\npub fn of(value: u32) -> Option<Self> {{ match value {{\n{of}_ => None }} }}\n}}\n"
    );
    let cases = lines(values, |(i, v)| format!("case {} = {i}", swift_case(v)));
    w!(swift, "enum Scene{name}: UInt32 {{\n{cases}}}\n");
}

fn rust_type(ty: &str, count: usize) -> String {
    if count == 1 {
        ty.into()
    } else {
        format!("[{ty}; {count}]")
    }
}

/// A record in Rust and C (which Swift imports), with a constructor of its plain fields.
fn record(
    rust: &mut String,
    c: &mut String,
    name: &str,
    fields: &[Value],
    extra: &[Value],
    defaults: &[Value],
) {
    let all: Vec<_> = fields.iter().chain(extra).flat_map(stored).collect();
    let plain: Vec<_> =
        fields.iter().filter(|f| !matches!(s(&f[1]), "str" | "list")).flat_map(stored).collect();
    let params =
        plain.iter().map(|(f, t, n)| format!("{f}: {}, ", rust_type(t, *n))).collect::<String>();
    let names = plain.iter().map(|(f, ..)| format!("{f}, ")).collect::<String>();
    let rest = if plain.len() < all.len() { "..Self::default()" } else { "" };
    let derive = "Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize";
    let pub_fields = lines(&all, |(f, ty, n)| {
        let attr =
            if defaults.iter().any(|field| field[0] == *f) { "#[serde(default)]\n" } else { "" };
        format!("{attr}pub {f}: {},", rust_type(ty, *n))
    });
    w!(
        rust,
        "#[derive({derive})]\n\
         #[repr(C)]\n\
         pub struct {name} {{\n{pub_fields}}}\n\
         impl {name} {{\n\
         /// A record of these values, its arena ranges empty.\n#[allow(clippy::too_many_arguments)]\n\
         pub fn new({params}) -> Self {{ Self {{ {names}{rest} }} }}\n}}\n"
    );
    let c_type = |ty: &str| match ty {
        "u64" => "uint64_t".into(),
        "i64" => "int64_t".into(),
        "f32" => "float".into(),
        "u32" => "uint32_t".into(),
        name => format!("ExactScene{name}"),
    };
    let fields = lines(&all, |(f, ty, n)| {
        if *n == 1 {
            format!("{} {f};", c_type(ty))
        } else {
            format!("{} {f}[{n}];", c_type(ty))
        }
    });
    w!(c, "typedef struct ExactScene{name} {{\n{fields}}} ExactScene{name};\n");
}

/// A UIKit/AppKit mapping can require a catalogue whose typed records carry its intent.
fn uikit_catalogue(table: &Value, row: &Value) -> bool {
    row["uikit_catalogue"]
        .as_str()
        .is_none_or(|feature| list(&table["tables"]).iter().any(|t| t["feature"] == feature))
}

/// Resolve a host's inherited base host (`"inherits"` in `scene.json`, `LLP 1258.001` D1).
fn host_inherits(host: &Value) -> Option<&str> {
    host["inherits"].as_str()
}

/// Resolve a host's tier in a tier/raises object, asserting no divergent override on inherited
/// hosts while Swift emits one shared UIKit/AppKit tier column (`P11`).
fn resolve_host_tier<'a>(map: &'a Value, host: &'a Value, context: &str) -> &'a str {
    let name = s(host);
    if let Some(base) = host_inherits(host) {
        let base_tier = s(&map[base]);
        if let Some(own) = map.get(name).and_then(Value::as_str) {
            assert_eq!(
                own, base_tier,
                "{context}: derived host `{name}` cannot override tier (`{own}` != `{base}` `{base_tier}`) while Swift shares one tier column"
            );
        }
        base_tier
    } else {
        s(&map[name])
    }
}

/// Each kind's role, flags, kernel node types and tier per host; its UIKit tier in Swift.
fn kinds(table: &Value, rust: &mut String, swift: &mut String) {
    let kinds = list(&table["kinds"]);
    let role = lines(kinds, |k| format!("Self::{} => Role::{},", s(k), camel(s(&k["role"]))));
    let flag = |f: &Value| format!("flag::{} | ", s(f).to_uppercase());
    let bits = |k: &Value| list(&k["flags"]).iter().map(flag).collect::<String>();
    let flags = lines(kinds, |k| format!("Self::{} => {}0,", s(k), bits(k)));
    let drawn = lines(kinds, |k| {
        format!("Self::{} => {},", s(k), k["drawn_by_role"].as_bool().unwrap_or(false))
    });
    let unnamed_images = lines(kinds, |k| format!("Self::{} => {},", s(k), k["role"] == "image"));
    let hosts = list(&table["hosts"]);
    let pairs = kinds.iter().flat_map(|k| hosts.iter().map(move |h| (s(k), h, &k["tier"])));
    let tier = lines(pairs, |(k, h, t)| {
        let resolved = resolve_host_tier(t, h, &format!("kind `{k}`"));
        format!("(Self::{k}, Host::{}) => Tier::{resolved},", camel(s(h)))
    });
    let from_names = kinds.iter().flat_map(|k| list(&k["from"]).iter().map(move |f| (s(k), s(f))));
    let from_names = lines(from_names, |(k, f)| {
        let guard = |(t, c)| (t, format!("Some({c:?})"));
        let (node_type, guard) = f.split_once(':').map_or((f, "_".into()), guard);
        format!("({node_type:?}, {guard}) => Some(Kind::{k}),")
    });
    let from = kinds.iter().flat_map(|k| list(&k["from"]).iter().map(move |f| (s(k), s(f))));
    let from = lines(from, |(k, f)| {
        let guard = |(t, c)| (t, format!("Some(ControlKind::{c})"));
        let (node_type, guard) = f.split_once(':').map_or((f, "_".into()), guard);
        format!("(NodeType::{node_type}, {guard}) => Some(Kind::{k}),")
    });
    let supported = |k: &Value, h: &Value| {
        let name = s(h);
        let base = host_inherits(h);
        let listed =
            list(&k["presented"]).iter().any(|p| s(p) == name || base.is_some_and(|b| s(p) == b));
        listed && !(name == "appkit" && k["uikit_only"] == true)
    };
    let appkit = hosts.iter().find(|h| s(h) == "appkit").unwrap();
    let appkit_kinds = kinds
        .iter()
        .filter(|k| supported(k, appkit))
        .map(|k| format!("Self::{}", s(k)))
        .collect::<Vec<_>>()
        .join(" | ");
    let presented = kinds.iter().flat_map(|k| hosts.iter().map(move |h| (k, h)));
    let presented = lines(presented, |(k, h)| {
        let name = s(h);
        let catalogue_ok = !matches!(name, "uikit" | "appkit") || uikit_catalogue(table, k);
        let on = supported(k, h) && catalogue_ok;
        format!("(Self::{}, Host::{}) => {on},", s(k), camel(name))
    });
    let floor = |h: &Value| format!("Host::{} => Tier::{},", camel(s(h)), s(&h["focusable"]));
    let floor = lines(hosts, floor);
    w!(
        rust,
        "impl Kind {{\n/// The role a node of this kind has unless its author names one.\n\
         pub fn role(self) -> Role {{ match self {{\n{role}}} }}\n#[allow(clippy::identity_op)]\npub fn flags(self) -> u32 {{ match self {{\n{flags}}} }}\n\
         pub fn decorative_when_unnamed(self) -> bool {{ match self {{\n{unnamed_images}}} }}\n\
         /// Whether a host supplies this control's appearance by its kind's role.\n\
         pub fn drawn_by_role(self) -> bool {{ match self {{\n{drawn}}} }}\n\
         /// The object a host makes for a node of this kind with these flags: the kind's column for\n\
         /// the host, raised to what the host's responder needs for a focusable node.\n\
         pub fn tier(self, host: Host, flags: u32) -> Tier {{\nlet t = match (self, host) {{\n{tier}}};\n\
         let floor = match host {{\n{floor}}};\n\
         if flags & flag::FOCUSABLE != 0 && (floor as u32) > (t as u32) {{ floor }} else {{ t }}\n}}\n\
         /// Whether AppKit supports this kind. Standalone apps select the native catalogue\n\
         /// for form controls, while presented() sees only the catalogue linked into the CLI.\n\
         #[cfg(feature = \"native_headers\")]\n\
         pub fn appkit_supported(self) -> bool {{ matches!(self, {appkit_kinds}) }}\n\
         /// Whether `host` presents a node of this kind; one that does not refuses it by name.\n\
         pub fn presented(self, host: Host) -> bool {{ match (self, host) {{\n{presented}}} }}\n}}\n\
         /// The kind a node presents as, given its schema node type and control kind.\n\
         pub fn kind_of_schema(node_type: exact_schema::NodeType, control: Option<exact_schema::ControlKind>) -> Option<Kind> {{\n\
         use exact_schema::{{ControlKind, NodeType}};\nmatch (node_type, control) {{\n{from}_ => None,\n}}\n}}\n\
         /// The kind a node presents as by node type and control kind names.\n\
         #[cfg(exact_core_no_std)]\n\
         pub fn kind_of_name(node_type: &str, control: Option<&str>) -> Option<Kind> {{\n\
         match (node_type, control) {{\n{from_names}_ => None,\n}}\n}}\n"
    );
    let low = |v: &Value| s(v).to_lowercase();
    let uikit = lines(kinds, |k| {
        format!("case .{}: t = .{}", swift_case(s(k)), swift_case(s(&k["tier"]["uikit"])))
    });
    let floor = low(&table["hosts"][0]["focusable"]);
    w!(
        swift,
        "extension SceneKind {{\n    @inline(__always)\n    func tier(_ flags: UInt32) -> SceneTier {{\n        let t: SceneTier\n        \
         switch self {{\n{uikit}        }}\n        \
         return flags & SceneFlag.focusable != 0 && t.rawValue < SceneTier.{floor}.rawValue ? .{floor} : t\n    }}\n}}\n"
    );
}

fn raises_tier(table: &Value) -> bool {
    table["raises"].as_object().is_some_and(|raises| raises.keys().any(|host| host != "android"))
}

/// A row raises its node unless all fields in `raises_unless` match. Even a
/// non-raising upsert can replace a raising row, so every change names its node.
fn raises(table: &Value, rust: &mut String, swift: &mut String) {
    let (mut held, mut named, mut uikit) = <[String; 3]>::default().into();
    let (mut conditions, mut mask_cases, mut mask_overflow) = <[String; 3]>::default().into();
    let mut raising_mask = 0u64;
    let mut has_non_view = false;
    let hosts = list(&table["hosts"]);
    let all_tables = list(&table["tables"]);
    let named_bit =
        |target: &str| all_tables.iter().position(|row| s(row) == target).map_or(0u64, table_bit);
    let (authored_bit, title_bit, menu_bit, pointer_bit) = (
        named_bit("Authored"),
        named_bit("AdvisoryTitle"),
        named_bit("ContextMenu"),
        named_bit("PointerTarget"),
    );
    for (idx, t) in all_tables.iter().enumerate().filter(|(_, t)| raises_tier(t)) {
        let (name, rows, r) = (s(t), s(&t["rows"]), &t["raises"]);
        let (low, up) = (name.to_lowercase(), s(&r["uikit"]).to_lowercase());
        raising_mask |= table_bit(idx);
        let tier = lines(hosts, |h| {
            let resolved = resolve_host_tier(r, h, &format!("table `{name}` raises"));
            format!("Host::{} => Tier::{resolved},", camel(s(h)))
        });
        let conditional = t.get("raises_unless").is_some();
        let raises = if let Some(exception) = t.get("raises_unless") {
            let predicate = exception
                .as_object()
                .expect("raises_unless must name fields")
                .iter()
                .map(|(field, value)| {
                    assert!(
                        list(&t["fields"])
                            .iter()
                            .any(|f| f[0] == *field && matches!(s(&f[1]), "u32" | "i64")),
                        "{name}.{field} must be an integer field"
                    );
                    let value = value.as_i64().expect("raises_unless expects integers");
                    format!("row.{field} != {value}")
                })
                .collect::<Vec<_>>()
                .join(" || ");
            assert!(!predicate.is_empty(), "empty raises_unless on {name}");
            w!(conditions, "        case .{low}:\n            let row = raw.assumingMemoryBound(to: ExactScene{name}.self).pointee\n            return {predicate}\n");
            format!("self.{rows}.get(&u64::from(node)).is_some_and(|(row, _)| {predicate})")
        } else {
            w!(conditions, "        case .{low}: return true\n");
            format!("self.{rows}.contains_key(&u64::from(node))")
        };
        let row_check = if conditional {
            format!("SceneTable.{low}.raisesTier(row(.{low}))")
        } else {
            format!("row(.{low}) != nil")
        };
        let (action_stmt, direct_line) = if up == "view" {
            ("return .view".to_string(), format!("if {row_check} {{ return .view }}"))
        } else {
            has_non_view = true;
            (
                format!("t = .{up}"),
                format!("if t.rawValue < SceneTier.{up}.rawValue && {row_check} {{ t = .{up} }}"),
            )
        };
        w!(held, "if {raises} {{ let r = match host {{ {tier} }}; if r as u32 > t as u32 {{ t = r; }} }}\n");
        w!(named, "n.extend(self.{rows}.iter().map(|r| r.node));\nn.extend(self.removals.iter().filter(|x| x.table == Table::{name} as u32).map(|x| x.key as u32));\n");
        w!(
            uikit,
            "        if t.rawValue < SceneTier.{up}.rawValue && has(.{low}) {{ {action_stmt} }}\n"
        );
        if idx < 63 {
            w!(mask_cases, "            case {idx}: {direct_line}\n");
        } else {
            w!(mask_overflow, "                {direct_line}\n");
        }
    }
    if !mask_overflow.is_empty() {
        w!(mask_cases, "            case 63:\n{mask_overflow}");
    }
    let tier_bind = if has_non_view { "var t = tier" } else { "let t = tier" };
    let active_tier_body = if raising_mask == 0 {
        "        return tier\n".to_string()
    } else {
        format!(
            "        {tier_bind}\n        if t == .view {{ return .view }}\n        \
             let active = activeTables & 0x{raising_mask:x}\n        if active == 0 {{ return t }}\n        \
             if activeTables == ~0 {{ return tier {{ $0.raisesTier(row($0)) }} }}\n        \
             var rem = active\n        while rem != 0 {{\n            let bit = rem.trailingZeroBitCount\n            \
             rem &= rem - 1\n            switch bit {{\n{mask_cases}            default: break\n            }}\n        }}\n        \
             return t\n"
        )
    };
    w!(rust, "impl Sides {{\n/// The node's tier on `host`: `own`, raised by the node's rows.\npub fn tier(&self, node: u32, host: Host, own: Tier) -> Tier {{\nlet mut t = own;\n{held}t\n}}\n}}\n\
        impl Revision {{\n/// The nodes whose rows this revision upserts or removes in a table that raises a tier.\npub fn raising(&self) -> Vec<u32> {{\nlet mut n = vec![];\n{named}n\n}}\n}}\n");
    w!(swift, "extension SceneTable {{\n    static let authoredBit: UInt64 = 0x{authored_bit:x}\n    \
        static let advisoryTitleBit: UInt64 = 0x{title_bit:x}\n    \
        static let contextMenuBit: UInt64 = 0x{menu_bit:x}\n    \
        static let pointerTargetBit: UInt64 = 0x{pointer_bit:x}\n    \
        @inline(__always)\n    func raisesTier(_ raw: UnsafeRawPointer?) -> Bool {{\n        guard let raw else {{ return false }}\n        switch self {{\n{conditions}        default: return false\n        }}\n    }}\n}}\n\
        extension ExactSceneNode {{\n    /// The node's UIKit tier, raised by its active rows.\n    @inline(__always)\n    func tier(_ has: (SceneTable) -> Bool) -> SceneTier {{\n        {tier_bind}\n        if t == .view {{ return .view }}\n{uikit}        return t\n    }}\n    \
        /// The node's UIKit tier, probing only tables present in `activeTables`.\n    @inline(__always)\n    func tier(activeTables: UInt64, row: (SceneTable) -> UnsafeRawPointer?) -> SceneTier {{\n{active_tier_body}    }}\n}}\n");
}

/// The side tables' generic access.
fn side(t: &Value, native: bool) -> String {
    let (name, plural, key) = (s(t), s(&t["rows"]), s(&list(&t["key"])[0]));
    let mut strs = list(&t["fields"]).iter().filter(|f| f[1] == "str").map(|f| s(&f[0]));
    let text = strs.next();
    assert!(strs.next().is_none(), "{name}: a side table holds at most one string");
    let range = text.map(|f| format!("(self.{f}_offset, self.{f}_count)"));
    let (get, set) = range
        .map_or(("(0, 0)".into(), "let _ = at;".into()), |r| (r.clone(), format!("{r} = at;")));
    let validation = list(&t["fields"])
        .iter()
        .filter_map(|f| {
            let field = s(&f[0]);
            if f[2].is_array() {
                let (low, high) = (&f[2][0], &f[2][1]);
                Some(format!("if !({low}..={high}).contains(&self.{field}) {{ return Err(\"{name}.{field} outside {low}..={high}; publish a valid value\".into()); }}\n"))
            } else if f[2].as_str() == Some("border_patterns") {
                Some(codegen_layout::pattern_check(native))
            } else if f[2].as_str() == Some("finite") {
                Some(format!("if !self.{field}.is_finite() {{ return Err(\"{name}.{field} must be finite; publish a valid value\".into()); }}\n"))
            } else if f[2].as_str() == Some("finite_nonneg") {
                Some(format!("if !self.{field}.is_finite() || self.{field} < 0.0 {{ return Err(\"{name}.{field} must be finite and non-negative; publish a valid value\".into()); }}\n"))
            } else {
                None
            }
        })
        .collect::<String>();
    let text_validation = match t["text_codec"].as_str() {
        Some("exka") => format!(
            "fn validate_text(&self, text: &str) -> Result<(), String> {{ \
             let (enter, exit) = crate::motion::decode_base64_wire(text)\
             .map_err(|e| format!(\"{name}.wire invalid: {{e}}; publish a valid EXKA payload\"))?; \
             let has_enter = self.flags & crate::motion::anim_flag::HAS_ENTER != 0; \
             let has_exit = self.flags & crate::motion::anim_flag::HAS_EXIT != 0; \
             if has_enter != !enter.is_empty() || has_exit != !exit.is_empty() {{ \
             return Err(\"{name}.flags disagree with EXKA enter/exit counts; publish consistent flags\".into()); }} \
             Ok(()) }}\n"
        ),
        Some(other) => panic!("{name}: unknown text_codec `{other}`"),
        None => "fn validate_text(&self, _text: &str) -> Result<(), String> { Ok(()) }\n".into(),
    };
    format!(
        "impl Side for {name} {{\nconst TABLE: Table = Table::{name};\nconst BY_NODE: bool = {};\nconst HAS_TEXT: bool = {};\n\
         #[allow(clippy::unnecessary_cast)]\nfn key(&self) -> u64 {{ self.{key} as u64 }}\nfn text(&self) -> (u32, u32) {{ {get} }}\n\
         fn set_text(&mut self, at: (u32, u32)) {{ {set} }}\n\
         fn rows(r: &Revision) -> &Vec<Self> {{ &r.{plural} }}\nfn rows_mut(r: &mut Revision) -> &mut Vec<Self> {{ &mut r.{plural} }}\n\
         fn of(s: &Sides) -> &Rows<Self> {{ &s.{plural} }}\nfn of_mut(s: &mut Sides) -> &mut Rows<Self> {{ &mut s.{plural} }}\n\
         fn validate(&self) -> Result<(), String> {{ {validation}Ok(()) }}\n{text_validation}}}",
        key == "node", text.is_some()
    )
}

/// The revision: one array per table, then each arena, each read by one rule and named by
/// its field; and the side tables' rows.
struct RevisionArray<'a> {
    id: usize,
    field: &'a str,
    rust: &'a str,
    swift: String,
    doc: String,
    sparse: bool,
}

fn revision_arrays(table: &Value) -> Vec<RevisionArray<'_>> {
    let tables = list(&table["tables"]);
    let c = |t: &Value| format!("ExactScene{}", s(t));
    let by_table = tables.iter().map(|t| {
        (s(&t["rows"]), s(t), c(t), format!("{} rows.", s(t)), t["sparse_extension"] == true)
    });
    let arenas = list(&table["arenas"]).iter().map(|a| {
        (s(a), s(&a["rust"]), s(&a["swift"]).into(), s(&a["doc"]).into(), a["sparse"] == true)
    });
    // The audio version bit distinguishes catalogues with one extra table before
    // the arenas. Within each family, reserve the sparse table's number even when
    // absent so the sparse arena that follows keeps its number.
    let (extensions, by_table): (Vec<_>, Vec<_>) = by_table.partition(|a| a.4);
    let (sparse, arenas): (Vec<_>, Vec<_>) = arenas.partition(|a| a.4);
    let held = table["reserved_arrays"].as_u64().unwrap_or(0) as usize;
    let before = by_table.len() + arenas.len() + extensions.len();
    by_table
        .into_iter()
        .chain(arenas)
        .chain(extensions)
        .chain(sparse)
        .enumerate()
        .map(|(i, (field, rust, swift, doc, sparse))| RevisionArray {
            id: if i < before { i } else { i + held },
            field,
            rust,
            swift,
            doc,
            sparse,
        })
        .collect()
}

fn revision(table: &Value, native: bool, rust: &mut String, swift: &mut String) {
    let sides = list(&table["tables"]).iter().filter(|t| s(t) != "Node").collect::<Vec<_>>();
    let extended = sides.iter().any(|t| t["sparse_extension"] == true);
    let arrays = revision_arrays(table);
    let names = arrays.iter().map(|a| (a.id, camel(a.field))).collect::<Vec<_>>();
    let numbered = names.iter().map(|(id, name)| (*id, name.as_str())).collect::<Vec<_>>();
    enumeration_numbered(rust, swift, "Array", &numbered, None);
    let fields = lines(&arrays, |RevisionArray { field: f, rust: ty, doc, sparse, .. }| {
        let serde = if *sparse {
            "#[serde(default, skip_serializing_if = \"Vec::is_empty\")]\n"
        } else {
            ""
        };
        format!("/// {doc}\n{serde}pub {f}: Vec<{ty}>,")
    });
    let at = lines(&arrays, |a| {
        format!(
            "Array::{} => (self.{f}.as_ptr().cast(), self.{f}.len()),",
            camel(a.field),
            f = a.field
        )
    });
    let size = lines(&arrays, |a| format!("+ self.{}.len() * size_of::<{}>()", a.field, a.rust));
    let rows = lines(&sides, |t| format!("pub {}: Rows<{}>,", s(&t["rows"]), s(t)));
    let clone_rows = lines(&sides, |t| {
        let field = s(&t["rows"]);
        format!("{field}: self.{field}.clone(),")
    });
    let each = lines(&sides, |t| format!("v.side::<{}>();", s(t)));
    let derive =
        "#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]";
    let strict = if extended { "" } else { "#[serde(deny_unknown_fields)]" };
    w!(
        rust,
        "/// One revision: a whole snapshot, or a change against the revision `header.base` names.\n\
         /// Rust retains these arrays until the consumer releases the entire revision.\n\
         {derive}{strict}\npub struct Revision {{\npub header: Header,\n{fields}}}\n\
         impl Revision {{\n/// An array's elements for a C reader: their address and count.\n\
         pub fn array(&self, array: Array) -> (*const u8, usize) {{ match array {{\n{at}}} }}\n\
         /// The bytes a consumer reads: the header and every array.\n\
         pub fn size(&self) -> usize {{ use core::mem::size_of;\nsize_of::<Header>()\n{size}}}\n}}\n\
         /// Each side table's rows by key, with the string each carries.\n\
         #[cfg_attr(not(test), derive(Clone))]\n\
         #[derive(Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]\n\
         pub struct Sides {{\n{rows}}}\n\
         #[cfg(test)] impl Clone for Sides {{\nfn clone(&self) -> Self {{\n\
         crate::apply_work::count_clone(self);\nself.clone_rows()\n}}\n}}\n\
         #[cfg(test)] impl Sides {{\npub(crate) fn clone_rows(&self) -> Self {{\nSelf {{\n{clone_rows}}}\n}}\n}}\n\
         /// Visit every side table.\npub fn each_side<V: Visit>(v: &mut V) {{\n{each}}}\n{}",
        lines(&sides, |t| side(t, native))
    );
    codegen_swift::node_ids(table, swift);
    let typed = lines(&arrays, |a| {
        format!(
            "@inline(__always) var {}: UnsafeBufferPointer<{}> {{ rows(.{}) }}",
            a.field,
            a.swift,
            a.field.replace('_', "")
        )
    });
    w!(
        swift,
        "protocol SceneRevision {{\n    var tableMask: UInt64 {{ get }}\n    func rows(_ array: SceneArray, _ count: inout Int) -> UnsafeRawPointer?\n}}\n\
         extension SceneRevision {{\n    @inline(__always) var tableMask: UInt64 {{ ~0 }}\n    \
         @inline(__always) private func rows<T>(_ array: SceneArray) -> UnsafeBufferPointer<T> {{\n        var n = 0\n        \
         return UnsafeBufferPointer(start: rows(array, &n)?.assumingMemoryBound(to: T.self), count: n)\n    }}\n{typed}}}\n"
    );
}

fn colour_roles(table: &Value, kernel: &Value, rust: &mut String) {
    let row = list(&table["tables"]).iter().find(|t| t["name"] == "ColourRoles").unwrap();
    let fields = || list(&row["fields"]).iter().filter(|f| f[1] == "ColourRole");
    let roles = ["none".into()]
        .into_iter()
        .chain(list(&kernel["colors"]).iter().map(|role| role[0].clone()))
        .collect::<Vec<Value>>();
    enumeration_with_default(rust, &mut String::new(), "ColourRole", &roles, Some("none"));
    let roles = lines(fields(), |f| format!("({:?}, self.{}),", s(&f[2]), s(&f[0])));
    w!(rust, "impl ColourRoles {{\n\
        /// The authored property and its role, in field order.\n\
        pub fn roles(&self) -> impl Iterator<Item = (&'static str, ColourRole)> {{\n\
        [{roles}].into_iter().filter(|&(_, role)| role != ColourRole::None)\n}}\n\
        #[cold]\npub fn refusal(&self, reader: &str) -> Option<String> {{\n\
        let (property, role) = self.roles().next()?;\n\
        let name = role.name();\n\
        let prefix = if name.starts_with(|c: char| c.is_ascii_lowercase()) {{ \"-exact-\" }} else {{ \"\" }};\n\
        Some(format!(\"{{reader}} does not present platform colour role `{{prefix}}{{name}}` for {{property}} (node {{}}); select a reader for that role\", self.node))\n}}\n}}\n");
}

fn swift_traits(v: &Value) -> String {
    let names = v.as_array().into_iter().flatten().map(|t| format!(".{}", s(t)));
    format!("[{}]", names.collect::<Vec<_>>().join(", "))
}

/// The accessibility state an `Authored` row carries, and the UIKit presentation of the roles
/// and states the accessibility source presents, compiled only into an app that uses one.
fn access(table: &Value, rust: &mut String) -> String {
    let states = list(&table["states"]);
    let mac_table = env::var_os("CARGO_CFG_EXACT_CORE_PRODUCT").is_none()
        || env::var_os("CARGO_CFG_EXACT_MAC_TABLE").is_some();
    let selected =
        states.iter().enumerate().filter(|(_, st)| mac_table || st["feature"] != "mac_table");
    let bits =
        lines(selected, |(i, st)| format!("pub const {}: u32 = 1 << {i};", s(st).to_uppercase()));
    w!(rust, "/// Accessibility state an `Authored` row carries, one bit each.\npub mod state {{\n{bits}}}\n");
    let mut swift = String::from("// Generated from scene/tables/scene.json.\nimport UIKit\n");
    let bits = lines(states.iter().enumerate(), |(i, st)| {
        format!("    static let {}: UInt32 = 1 << {i}", s(st))
    });
    w!(swift, "enum SceneState {{\n{bits}}}\n");
    let roles = list(&table["roles"]);
    let mapped = roles.iter().filter(|r| r["uikit"]["feature"] == "accessibility");
    let access = lines(mapped, |r| {
        let u = &r["uikit"];
        let flag = |k: &str| u[k].as_bool().unwrap_or(false);
        let base_traits = swift_traits(&u["traits"]);
        let (prep, traits_expr) = match u["ios17_traits"].as_array().filter(|t| !t.is_empty()) {
            Some(_) => {
                let extra = swift_traits(&u["ios17_traits"]);
                (
                    format!(
                        "\n            var t: UIAccessibilityTraits = {base_traits}\n            if #available(iOS 17.0, *) {{ t.formUnion({extra}) }}\n           "
                    ),
                    "t".to_owned(),
                )
            }
            None => (String::new(), base_traits),
        };
        let mapping = format!(
            "        case .{}:{prep} return SceneAccess(element: {}, traits: {traits_expr}, container: .{}, named: {}, modal: {}, percent: {})",
            swift_case(s(r)),
            flag("element"),
            u["container"].as_str().unwrap_or("none"),
            flag("named"),
            flag("modal"),
            u["value"] == "percent"
        );
        if let Some(flag) = u["swift_flag"].as_str() {
            format!("#if {flag}\n{mapping}\n#endif")
        } else {
            mapping
        }
    });
    let control =
        roles.iter().filter(|r| r["control"] == true).map(|r| format!(".{}", swift_case(s(r))));
    let control = control.collect::<Vec<_>>().join(", ");
    let control_body = if control.is_empty() {
        "false".to_string()
    } else {
        format!("switch self {{ case {control}: return true; default: return false }}")
    };
    let selected = states
        .iter()
        .filter(|st| st["uikit"] == "selected")
        .map(|st| format!("SceneState.{}", s(st)));
    let selected = selected.collect::<Vec<_>>().join(" | ");
    w!(
        swift,
        "/// A role's UIKit presentation: an element with traits, or a container that is no element.\n\
         struct SceneAccess {{ let element: Bool; let traits: UIAccessibilityTraits; let container: UIAccessibilityContainerType; let named: Bool; let modal: Bool; let percent: Bool }}\n\
         extension SceneRole {{\n    /// The accessibility source's presentation, or nil for a role the core applier presents.\n    var access: SceneAccess? {{\n        switch self {{\n{access}        default: return nil\n        }}\n    }}\n    \
         /// A role a person operates: its content names it and is not read apart.\n    var control: Bool {{ {control_body} }}\n}}\n\
         /// The traits a node's state adds to its role's.\nfunc stateTraits(_ state: UInt32) -> UIAccessibilityTraits {{ state & ({selected}) != 0 ? .selected : [] }}\n"
    );
    swift
}

mod codegen_entry;
mod codegen_exgl;
mod codegen_kotlin;
mod codegen_layout;
mod codegen_motion;
mod codegen_shadow;
mod codegen_swift;
mod native_build;
mod vector_build;
fn main() {
    println!("cargo:rustc-check-cfg=cfg(exact_apple_canvas)");
    println!("cargo:rustc-check-cfg=cfg(exact_canvas_images)");
    println!("cargo:rustc-check-cfg=cfg(exact_canvas_measure)");
    for cfg in [
        "typography",
        "audio",
        "hatches",
        "native",
        "geometry_observers",
        "host_appkit",
        "scene_admission",
        "scene_colours",
        "no_scene_colours",
        "text_root",
        "vectors",
        "vector_images",
        "sdui",
        "tier2_text",
    ] {
        println!("cargo:rustc-check-cfg=cfg(exact_{cfg})");
    }
    let images = env!("CARGO_PKG_NAME") == "exact-scene-images";
    // The base iOS catalogue and the core without std share the smaller map implementation.
    println!("cargo:rustc-check-cfg=cfg(exact_chunked_rows)");
    let base_ios = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios")
        && env::var_os("CARGO_CFG_EXACT_NATIVE").is_none()
        && env::var_os("CARGO_CFG_EXACT_TYPOGRAPHY").is_none()
        && !images;
    if !base_ios && env::var_os("CARGO_CFG_EXACT_CORE_NO_STD").is_none() {
        println!("cargo:rustc-cfg=exact_chunked_rows");
    }
    println!("cargo:rustc-check-cfg=cfg(exact_scene_images)");
    if scene_colours() {
        println!("cargo:rustc-cfg=exact_scene_colours");
        if images || env::var_os("CARGO_CFG_EXACT_CANVAS_IMAGES").is_some() {
            println!("cargo:rustc-cfg=exact_scene_images");
        }
    }
    let prefix = if images { "../" } else { "" };
    for path in [
        "src/revision.rs",
        "tables/exgl.json",
        "tables/motion.json",
        "tables/shadows.json",
        "tables/scene.json",
        "../kernel/tables/schema.json",
    ] {
        println!("cargo:rerun-if-changed={prefix}{path}");
    }
    if images {
        env::set_current_dir("..").unwrap();
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    if images {
        let kernel = read_table("../kernel/tables/schema.json");
        let mut swift = String::new();
        enumeration(
            &mut String::new(),
            &mut swift,
            "KernelSymbolRendering",
            list(&kernel["enums"]["SymbolRendering"]["values"]),
        );
        swift.push_str(
            "private func nativeSymbolInk(_ role: UInt32) -> SymbolInk? {\n  switch role {\n",
        );
        for (index, row) in list(&kernel["colors"]).iter().enumerate() {
            if s(&row[0]).starts_with("system-") && row[2] == row[3] {
                let name = s(&row[2]).strip_suffix("Color").unwrap();
                w!(swift, "  case {}: return .{name}\n", index + 1);
            }
        }
        swift.push_str("  default: return nil\n  }\n}\n");
        fs::write(out.join("SymbolInk.swift"), swift).unwrap();
    }
    let exgl_table = read_table("tables/exgl.json");
    let (exgl_rust, exgl_swift, exgl_kotlin) = codegen_exgl::generate(&exgl_table);
    fs::write(out.join("exgl.rs"), exgl_rust).unwrap();
    fs::write(out.join("ExglWire.swift"), exgl_swift).unwrap();
    fs::write(out.join("ExglWire.kt"), exgl_kotlin).unwrap();
    let shadow_table = read_table("tables/shadows.json");
    let (shadow_rust, shadow_swift, shadow_kotlin) = codegen_shadow::generate(&shadow_table);
    fs::write(out.join("shadow.rs"), shadow_rust).unwrap();
    fs::write(out.join("ShadowWire.swift"), shadow_swift).unwrap();
    fs::write(out.join("ShadowWire.kt"), shadow_kotlin).unwrap();
    let motion_table = read_table("tables/motion.json");
    let (motion_rust, motion_swift) = codegen_motion::generate(&motion_table);
    fs::write(out.join("motion.rs"), motion_rust).unwrap();
    fs::write(out.join("MotionWire.swift"), motion_swift).unwrap();
    fs::copy("src/revision.rs", out.join("body-images.rs")).unwrap();
    let mut table = read_table("tables/scene.json");
    select_geometry(&mut table, env::var_os("CARGO_CFG_EXACT_GEOMETRY_OBSERVERS").is_some());
    table["uikit_styles"]["native"] =
        table["native_style_groups"].as_object().unwrap().keys().cloned().collect();
    if !images && env::var_os("CARGO_FEATURE_NATIVE_HEADERS").is_some() {
        optional_headers(&table, &out);
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android")
        && env::var_os("CARGO_CFG_EXACT_HATCHES").is_some()
    {
        panic!("exact_hatches is UIKit-only and is not supported on Android");
    }
    if env::var_os("CARGO_CFG_EXACT_AUDIO").is_none() {
        omit(&mut table, &["tables"], "audio");
    }
    if env::var_os("CARGO_CFG_EXACT_HATCHES").is_none() {
        omit(&mut table, &["tables"], "hatches");
    }
    let mut vectors_base = table.clone();
    omit(&mut vectors_base, &["tables"], "tier2_text");
    for (flavor, suffix) in [
        (0, "-images-vectors"),
        (1, "-images-vectors-typography"),
        (2, "-images-vectors-native"),
        (3, "-images-vectors-admission"),
    ] {
        generate_vector_headers(&vectors_base, flavor, suffix);
    }
    if env::var_os("CARGO_FEATURE_NATIVE_HEADERS").is_some() {
        generate_tier2_headers(&table);
    }
    let runtime = Runtime::from_cargo();
    table = runtime.catalogue(&table);
    if !runtime.tier2_text {
        omit(&mut table, &["tables"], "tier2_text");
    }
    for catalogue in ["native", "admission"] {
        let mut native = with_typography(&table, catalogue);
        if catalogue == "native" {
            omit(&mut native, &["tables"], "admission");
        }
        generate_pair(native, &format!("-{catalogue}"));
    }
    runtime.filter(&mut table);
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android")
        && env::var_os("CARGO_CFG_EXACT_SDUI").is_none()
    {
        omit(&mut table, &["tables"], "sdui");
    }
    if !runtime.native && env::var_os("CARGO_FEATURE_NATIVE_HEADERS").is_none() {
        table["uikit_styles"]["native"] = Value::Array(vec![]);
    }
    if !images && env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        let selected = runtime.reader_table(table.clone());
        let kernel = read_table("../kernel/tables/schema.json");
        let (kotlin, rust) = codegen_kotlin::generate(&selected, &kernel);
        fs::write(out.join("SceneGenerated.kt"), kotlin).unwrap();
        fs::write(out.join("scene-android.rs"), rust).unwrap();
    }
    generate_pair(with_typography(&table, "typography"), "-typography");
    generate(&table, "-images");
    omit_images(&mut table);
    table["version"] = table["core_version"].clone();
    generate(&table, "");
    if !images {
        focus_extension_layouts(&table);
    }
}

fn select_geometry(table: &mut Value, enabled: bool) {
    if enabled {
        let events = table["geometry_events"].take();
        table["native_events"].as_array_mut().unwrap().extend(list(&events).iter().cloned());
        for row in table["tables"].as_array_mut().unwrap() {
            if let Value::Array(fields) = row["geometry_fields"].take() {
                row["native_fields"].as_array_mut().unwrap().extend_from_slice(&fields);
                row["default_fields"] = Value::Array(fields);
            }
        }
    }
}

pub(crate) fn read_table(path: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

pub(crate) struct Runtime {
    pub admission: bool,
    pub native: bool,
    pub typography: bool,
    pub images: bool,
    pub vectors: bool,
    pub tier2_text: bool,
}

impl Runtime {
    fn from_cargo() -> Self {
        let selected = |name: &str| env::var_os(format!("CARGO_CFG_EXACT_{name}")).is_some();
        Self {
            admission: selected("SCENE_ADMISSION"),
            native: selected("NATIVE"),
            typography: selected("TYPOGRAPHY"),
            images: selected("CANVAS_IMAGES"),
            vectors: selected("VECTORS"),
            tier2_text: selected("TIER2_TEXT"),
        }
    }

    fn catalogue(&self, table: &Value) -> Value {
        // Android's tier mask records presence alone, including for Android-only rows.
        for row in list(&table["tables"]).iter().filter(|row| row.get("raises_unless").is_some()) {
            assert_eq!(
                row["raises"]["android"],
                "Nothing",
                "{} must not raise the Android tier",
                s(row)
            );
        }
        let flavor = if self.admission {
            3
        } else if self.native {
            2
        } else {
            u64::from(self.typography)
        };
        vector_build::select(table, self.vectors, flavor)
    }

    fn filter(&self, table: &mut Value) {
        if !self.tier2_text {
            omit(table, &["tables"], "tier2_text");
        }
        if !self.admission {
            omit(table, &["tables"], "admission");
        }
        if self.native {
            let version = if self.admission { "admission_version" } else { "native_version" };
            table["typography_version"] = table[version].clone();
        } else {
            omit(table, &["tables", "records", "observations"], "native");
        }
    }

    fn reader_table(&self, mut table: Value) -> Value {
        if self.typography || self.images {
            table = with_typography(&table, "typography");
        } else {
            table["version"] = table["core_version"].clone();
        }
        if !self.images {
            omit_images(&mut table);
        }
        table
    }
}

#[cfg(test)]
pub(crate) fn selected_android(mut source: Value, runtime: &Runtime) -> Value {
    select_geometry(&mut source, cfg!(exact_geometry_observers));
    let mut selected = runtime.catalogue(&source);
    omit(&mut selected, &["tables"], "audio");
    omit(&mut selected, &["tables"], "hatches");
    runtime.filter(&mut selected);
    #[cfg(all(target_os = "android", not(exact_sdui)))]
    omit(&mut selected, &["tables"], "sdui");
    runtime.reader_table(selected)
}

#[cfg(test)]
pub(crate) fn android_reader_from_source(source: Value, runtime: &Runtime) -> (String, String) {
    codegen_kotlin::generate(
        &selected_android(source, runtime),
        &read_table("../kernel/tables/schema.json"),
    )
}

fn focus_wire(layout: &codegen_layout::Layout<'_>) -> (String, String, usize) {
    let name = layout.name;
    let (mut decode, mut encode, mut bytes) = (String::new(), String::new(), 0);
    for field in &layout.fields {
        let (field, ty, offset) = (&field.name, field.ty, field.offset);
        let width = match ty {
            "u32" => 4,
            "u64" | "i64" => 8,
            _ => panic!("{name}.{field} has no focus wire width"),
        };
        assert_eq!(
            bytes, offset,
            "{name}.{field}: focus wire offset differs from the record layout"
        );
        let end = bytes + width;
        w!(decode, "{field}: {ty}::from_le_bytes(head[{bytes}..{end}].try_into().ok()?),");
        w!(encode, "out.extend_from_slice(&self.{field}.to_le_bytes());");
        bytes = end;
    }
    assert_eq!(bytes, layout.size, "{name}: focus wire length differs from the record stride");
    (decode, encode, bytes)
}

#[cfg(test)]
pub(crate) fn assert_focus_layout(focus: &Value) {
    for layout in codegen_layout::records(list(&focus["records"]), false) {
        focus_wire(&layout);
    }
}

fn focus_extension_layouts(table: &Value) {
    let focus = &table["focus_extension"];
    let mut rust = String::new();
    let mut c = String::new();
    let layouts = codegen_layout::records(list(&focus["records"]), false);
    for (row, layout) in list(&focus["records"]).iter().zip(layouts) {
        let (name, fields) = (s(row), list(&row["fields"]));
        record(&mut rust, &mut c, name, fields, &[], &[]);
        layout.rust(&mut rust);
    }
    codegen_layout::rust_catalogue(
        &mut rust,
        "FOCUS_RECORD_LAYOUTS",
        "crate",
        list(&focus["records"]),
        false,
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("scene-focus-layouts.rs"), rust).unwrap();
}

// Optional per-app UIKit rows (audio, hatches) carry version bits and matching
// generated header selectors so archive and Swift readers cannot disagree.
fn optional_headers(source: &Value, out: &std::path::Path) {
    let mut arms = String::new();
    for (audio, hatches) in [(true, false), (false, true), (true, true)] {
        let mut base = source.clone();
        if !audio {
            omit(&mut base, &["tables"], "audio");
        }
        if !hatches {
            omit(&mut base, &["tables"], "hatches");
        }
        for vectors in [false, true] {
            for admission in [false, true] {
                for tier2 in [false, true] {
                    for images in [false, true] {
                        let runtime = Runtime {
                            admission,
                            native: true,
                            typography: true,
                            images,
                            vectors,
                            tier2_text: tier2,
                        };
                        let mut selected = runtime.catalogue(&base);
                        runtime.filter(&mut selected);
                        let table = runtime.reader_table(selected);
                        let key =
                            format!("{audio},{hatches},{admission},{vectors},{images},{tier2}");
                        let suffix = format!("-opt-{}", key.replace(',', "-"));
                        generate(&table, &suffix);
                        w!(arms, "({key}) => scene_header_pair!({suffix:?}),\n");
                    }
                }
            }
        }
    }
    fs::write(
        out.join("optional_headers.rs"),
        format!("match selection {{ {arms} _ => unreachable!() }}"),
    )
    .unwrap();
}

fn generate_tier2_headers(source: &Value) {
    let base = vector_build::select(source, false, 0);
    for catalogue in ["native", "admission"] {
        let mut t = with_typography(&base, catalogue);
        if catalogue == "native" {
            omit(&mut t, &["tables"], "admission");
        }
        generate_pair(t, &format!("-{catalogue}-tier2"));
    }
    let mut non_native = base;
    omit(&mut non_native, &["tables"], "admission");
    omit(&mut non_native, &["tables", "records", "observations"], "native");
    generate_pair(with_typography(&non_native, "typography"), "-typography-tier2");
    non_native["version"] = non_native["core_version"].clone();
    generate_pair(non_native, "-tier2");
    for (flavor, suffix) in [
        (0, "-images-vectors-tier2"),
        (1, "-images-vectors-typography-tier2"),
        (2, "-images-vectors-native-tier2"),
        (3, "-images-vectors-admission-tier2"),
    ] {
        generate_vector_headers(source, flavor, suffix);
    }
}

fn generate_vector_headers(source: &Value, flavor: u64, suffix: &str) {
    let mut table = vector_build::headers(source, flavor);
    generate(&table, suffix);
    if env!("CARGO_PKG_NAME") == "exact-scene"
        && env::var_os("CARGO_FEATURE_NATIVE_HEADERS").is_some()
    {
        // Match the core publisher's image-free table.
        omit_images(&mut table);
        generate(&table, suffix.strip_prefix("-images").unwrap());
    }
}

fn generate_pair(mut table: Value, suffix: &str) {
    generate(&table, &format!("-images{suffix}"));
    omit_images(&mut table);
    generate(&table, suffix);
}

fn omit_images(table: &mut Value) {
    omit(table, &["kinds", "tables", "records", "observations"], "images");
}

fn omit(table: &mut Value, keys: &[&str], feature: &str) {
    for key in keys {
        table[key].as_array_mut().unwrap().retain(|r| r["feature"] != feature);
    }
}

fn with_typography(table: &Value, version: &str) -> Value {
    let mut out = table.clone();
    out["version"] = table[format!("{version}_version")].clone();
    add_typography(&mut out);
    out
}
fn add_typography(table: &mut Value) {
    for row in table["tables"].as_array_mut().unwrap() {
        if let Some(fields) = row["typography_fields"].as_array().cloned() {
            row["fields"].as_array_mut().unwrap().extend(fields);
        }
    }
}
fn scene_colours() -> bool {
    env::var("CARGO_CFG_TARGET_OS").expect("Cargo target OS") != "ios"
        && env::var_os("CARGO_CFG_EXACT_NO_SCENE_COLOURS").is_none()
}
fn generate(table: &Value, suffix: &str) {
    let mut seen_sparse = false;
    for row in list(&table["tables"]) {
        if row["sparse_extension"] == true {
            seen_sparse = true;
        } else {
            assert!(
                !seen_sparse,
                "non-sparse table {} follows a sparse_extension table in scene.json; keep sparse_extension tables last so Table discriminants match across Rust, Swift, and Kotlin (LLP 1252 D2.1)",
                s(row)
            );
        }
    }
    let mut literal = table.clone();
    let tables = literal["tables"].as_array_mut().unwrap();
    let all = tables.len();
    tables.retain(|r| r["sparse_extension"] != true);
    literal["reserved_arrays"] = (all - tables.len()).into();
    generate_catalogue(&literal, suffix, false);
    if scene_colours() {
        generate_catalogue(table, suffix, true);
    }
}
fn generate_catalogue(table: &Value, suffix: &str, colours: bool) {
    let mut version = table["version"].as_u64().unwrap();
    if list(&table["tables"]).iter().any(|row| row["feature"] == "audio") {
        version |= table["audio_version_bit"].as_u64().unwrap();
    }
    if list(&table["tables"]).iter().any(|row| row["feature"] == "hatches") {
        version |= table["hatches_version_bit"].as_u64().unwrap();
    }
    let mut rust = format!("pub const SCHEMA: u32 = {version};\n");
    let mut c = String::from("#pragma once\n#include <stdint.h>\n");
    let mut swift = format!(
        "// Generated from scene/tables/scene.json.\n#if canImport(CoreGraphics)\nimport CoreGraphics\n#endif\nimport Foundation\n#if canImport(UIKit)\nimport UIKit\n#elseif canImport(AppKit)\nimport AppKit\n#endif\nlet sceneSchema: UInt32 = {version}\n"
    );
    let records = [("Tier", "tiers"), ("Role", "roles"), ("Presentation", "presentations")];
    let tables = [("Host", "hosts"), ("Kind", "kinds"), ("Table", "tables"), ("Phase", "phases")];
    for (name, key) in records.into_iter().chain(tables).chain([("Observed", "observations")]) {
        enumeration(&mut rust, &mut swift, name, list(&table[key]));
    }
    let kernel: Value =
        serde_json::from_str(&fs::read_to_string("../kernel/tables/schema.json").unwrap()).unwrap();
    if colours {
        colour_roles(table, &kernel, &mut rust);
    }
    let paragraphs = list(&table["tables"]).iter().any(|row| {
        row["name"] == "TextStyle" && list(&row["fields"]).iter().any(|field| field[0] == "clamp")
    });
    let paragraph_enums: &[&str] = if paragraphs {
        &[
            "WhiteSpace",
            "TextOverflow",
            "FontVariantNumeric",
            "Hyphens",
            "TextBoxTrim",
            "TextBoxEdge",
        ]
    } else {
        &[]
    };
    for name in ["TextAlign", "FontStyle", "Direction", "BorderStyle"]
        .into_iter()
        .chain(paragraph_enums.iter().copied())
    {
        enumeration(
            &mut rust,
            &mut swift,
            &format!("Kernel{name}"),
            list(&kernel["enums"][name]["values"]),
        );
    }
    if paragraphs {
        let values = list(&kernel["enums"]["TextDecorationLine"]["values"]);
        let bit =
            |name: &str| values.iter().position(|v| v == name).expect("decoration enum") as u32;
        assert_eq!(bit("underline line-through"), bit("underline") | bit("line-through"));
        let mut cases = String::new();
        for (index, value) in values.iter().enumerate() {
            let attributes = ["underlineStyle", "strikethroughStyle"]
                .map(|key| {
                    let on = list(&table["uikit_decoration"][s(value)]).iter().any(|v| v == key);
                    format!(".{key}: {}", if on { "NSUnderlineStyle.single.rawValue" } else { "0" })
                })
                .join(", ");
            w!(cases, "case {index}: return [{attributes}]\n");
        }
        w!(swift, "#if canImport(UIKit) || canImport(AppKit)\nfunc textDecoration(_ raw: UInt32) -> [NSAttributedString.Key: Any] {{ switch raw {{ {cases}default: preconditionFailure(\"unknown text decoration; extend the scene table\") }} }}\n#endif\n");
    }
    let styles = list(&kernel["styles"])
        .iter()
        .map(|s| format!("static let {}: UInt32 = {}\n", s["field"].as_str().unwrap(), s["bit"]))
        .collect::<String>();
    w!(swift, "enum SceneStyle {{\n{styles}}}\n");
    let align = table["uikit_alignment"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| format!("case .{k}: return .{}\n", s(v)))
        .collect::<String>();
    w!(swift, "#if canImport(UIKit) || canImport(AppKit)\nfunc textAlignment(_ raw: UInt32) -> NSTextAlignment {{ switch SceneKernelTextAlign(rawValue:raw)! {{ {align}case .end: preconditionFailure(\"unresolved text-align end; resolve its direction in the scene\") }} }}\n#endif\n");
    w!(
        rust,
        "pub const UIKIT_HEADING_PROPERTY: u32 = {};\n",
        list(&kernel["props"]).iter().find(|p| p["name"] == "accessibilityHeadingLevel").unwrap()
            ["id"]
    );
    if list(&table["tables"]).iter().any(|r| r["feature"] == "native") {
        native_build::generate(table, &mut rust, &mut swift);
    }
    if env::var_os("CARGO_FEATURE_NATIVE_HEADERS").is_some() {
        let props: Vec<_> = list(&table["native_props"]).iter().map(s).collect();
        let typography: Vec<_> = list(&table["uikit_styles"]["typography"]).iter().map(s).collect();
        let groups: Vec<_> = table["native_style_groups"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(field, group)| (field, s(group)))
            .collect();
        w!(rust, "pub const NATIVE_PROPS: &[&str] = &{props:?};\n");
        w!(rust, "pub const NATIVE_STYLE_GROUPS: &[(&str, &str)] = &{groups:?};\n");
        w!(rust, "pub const TYPOGRAPHY_STYLES: &[&str] = &{typography:?};\n");
    }
    let mut disposition = String::new();
    for style in list(&kernel["styles"]) {
        let (id, name) = (&style["bit"], s(&style["field"]));
        let rules = &table["uikit_styles"];
        let has = |key| list(&rules[key]).iter().any(|v| s(v) == name);
        let carried = has("carried")
            || has("native")
            || (suffix.starts_with("-images") && has("images"))
            || name.starts_with("border_")
            || (style["layout"] == true && style["text"] != true);
        w!(
            disposition,
            "{id} => ({name:?}, {}, {}, {}),\n",
            carried,
            has("heading"),
            has("styled")
        );
    }
    w!(rust, "/// UIKit's declared disposition: name, carried, heading-only, styled link.\npub fn uikit_style(id:u32) -> Option<(&'static str,bool,bool,bool)> {{ Some(match id {{\n{disposition}_ => return None }}) }}\n");
    let flags: Vec<(usize, &str)> = list(&table["flags"]).iter().map(s).enumerate().collect();
    let bits = lines(&flags, |(i, f)| format!("pub const {}: u32 = 1 << {i};", f.to_uppercase()));
    w!(rust, "/// Node flags, one bit each.\npub mod flag {{\n{bits}}}\n");
    let bits = lines(&flags, |(i, f)| format!("static let {f}: UInt32 = 1 << {i}"));
    w!(swift, "enum SceneFlag {{\n{bits}}}\n");
    kinds(table, &mut rust, &mut swift);
    let roles = list(&table["roles"]);
    let role = |r: &Value| camel(s(r));
    let name_from = |r: &Value| s(&r["name_from"]).to_string();
    let content = lines(roles, |r| format!("Self::{} => {},", role(r), name_from(r) == "content"));
    let takes = lines(roles, |r| format!("Self::{} => {},", role(r), name_from(r) != "prohibited"));
    let control = lines(roles, |r| format!("Self::{} => {},", role(r), r["control"] == true));
    let contains = lines(roles, |r| {
        let owned = r["contains"].as_array().map_or(&[][..], |c| c.as_slice()).iter();
        let owned = owned.map(|c| format!("Role::{}", camel(s(c)))).collect::<Vec<_>>().join(", ");
        format!("Self::{} => &[{owned}],", role(r))
    });
    let aliases = roles.iter().flat_map(|r| {
        let of = r["aliases"].as_array().map_or(&[][..], |a| a.as_slice()).iter();
        of.map(move |a| format!("({:?}, Role::{}), ", s(a), role(r)))
    });
    let aliases = aliases.collect::<String>();
    let hosts = list(&table["hosts"]);
    let implicit = |r: &Value| list(&table["kinds"]).iter().any(|k| k["role"] == r["name"]);
    let presented = roles.iter().flat_map(|r| hosts.iter().map(move |h| (r, h)));
    let presented = lines(presented, |(r, h)| {
        let on = match s(&h["roles"]) {
            "every" => true,
            column if r[column] == "implicit" => implicit(r),
            column => {
                let present_own = !r[column].is_null();
                let present_base = host_inherits(h).is_some_and(|base| !r[base].is_null());
                (present_own || present_base) && uikit_catalogue(table, r)
            }
        };
        format!("(Self::{}, Host::{}) => {on},", role(r), camel(s(h)))
    });
    let from = |p: &Value| {
        list(&p["from"]).iter().map(|f| format!("{:?}", s(f))).collect::<Vec<_>>().join(" | ")
    };
    let kernel = lines(list(&table["presentations"]), |p| {
        format!("{} => Some(Self::{}),", from(p), camel(s(p)))
    });
    w!(
        rust,
        "impl Role {{\n/// Whether a node of this role is named by its text content when its author gave no label.\n\
         pub fn from_content(self) -> bool {{ match self {{\n{content}}} }}\n\
         /// Whether a node of this role takes an accessible name (WAI-ARIA 1.2 §5.2.8.6 lists those\n\
         /// that cannot be named).\n\
         pub fn takes_name(self) -> bool {{ match self {{\n{takes}}} }}\n\
         /// Whether a person operates a node of this role: a widget role (WAI-ARIA 1.2 §5.3.2).\n\
         pub fn control(self) -> bool {{ match self {{\n{control}}} }}\n\
         /// The roles a node of this role owns (WAI-ARIA 1.2's required owned elements).\n\
         pub fn contains(self) -> &'static [Role] {{ match self {{\n{contains}}} }}\n\
         /// Whether `host` presents a node of this role; one that does not refuses it by name.\n\
         pub fn presented(self, host: Host) -> bool {{ match (self, host) {{\n{presented}}} }}\n}}\n\
         /// Another spelling ARIA gives a role, and the role it names.\n\
         pub const ROLE_ALIASES: &[(&str, Role)] = &[{aliases}];\n\
         impl Presentation {{\n/// The presentation the kernel's spelling names.\n\
         pub fn from_kernel(name: &str) -> Option<Self> {{ match name {{\n{kernel}_ => None }} }}\n}}\n"
    );
    // A role UIKit does not present has no trait: the host refuses it before it is read.
    let trait_of = |r: &Value| {
        // An implicit role must work even when no authored role selects the presenter.
        if r["uikit"]["implicit"] == true && implicit(r) {
            return swift_traits(&r["uikit"]["traits"]);
        }
        let Some(base) = r["uikit"].as_str().filter(|t| !t.is_empty()) else {
            return "[]".into();
        };
        match r["uikit_text_trait"].as_str() {
            Some(extra) => {
                format!("kind() == SceneKind.text.rawValue ? [.{base}, .{extra}] : .{base}")
            }
            None => format!(".{base}"),
        }
    };
    let traits =
        lines(roles, |r| format!("        case .{}: return {}", swift_case(s(r)), trait_of(r)));
    w!(
        swift,
        "#if canImport(UIKit)\nimport UIKit\nextension SceneRole {{\n    func traits(for kind: @autoclosure () -> UInt32?) -> UIAccessibilityTraits {{\n        \
         switch self {{\n{traits}        }}\n    }}\n}}\n#endif\n"
    );
    let native = list(&table["tables"]).iter().any(|r| r["feature"] == "native");
    let rows = || list(&table["records"]).iter().chain(list(&table["tables"]));
    let layouts = codegen_layout::records(rows(), native);
    if env!("CARGO_PKG_NAME") == "exact-scene" {
        codegen_layout::image_projection(&mut rust, table, &layouts);
    }
    let mut layout_code = String::new();
    for (r, layout) in rows().zip(layouts) {
        let extra = r["native_fields"].as_array().filter(|_| native);
        let extra = extra.map_or(&[][..], Vec::as_slice);
        let geometry = r["geometry_fields"].as_array().filter(|_| native);
        if let Some(fields) = geometry {
            w!(c, "#ifdef EXACT_GEOMETRY_OBSERVERS\n");
            let expanded = [extra, fields.as_slice()].concat();
            record(&mut String::new(), &mut c, s(r), list(&r["fields"]), &expanded, &[]);
            for event in list(&table["geometry_events"]) {
                let name = s(&event[0]).to_uppercase();
                w!(c, "#define EXACT_GEOMETRY_{name} {}U\n", event[1]);
            }
            w!(c, "#else\n");
        }
        let defaults = r["default_fields"].as_array().map_or(&[][..], Vec::as_slice);
        record(&mut rust, &mut c, s(r), list(&r["fields"]), extra, defaults);
        if geometry.is_some() {
            w!(c, "#endif\n");
        }
        layout.rust(&mut layout_code);
        if let Some(bit) = r["accent_shift"].as_u64() {
            w!(rust, "impl BorderPattern {{ pub const ACCENT_SHIFT: u32 = {bit}; }}\n");
            w!(swift, "extension ExactSceneBorderPattern {{\n    var accentMask: UInt32 {{ styles >> {bit} }}\n    var patterns: UInt32 {{ styles & ((1 << {bit}) - 1) }}\n}}\n");
        }
        codegen_entry::order(r, &mut rust, &mut swift, &mut c);
    }
    let access = access(table, &mut rust);
    revision(table, native, &mut rust, &mut swift);
    raises(table, &mut rust, &mut swift);
    let hidden = list(&table["states"]).iter().position(|st| s(st) == "hidden").unwrap();
    w!(swift, "private let sceneHidden: UInt32 = 1 << {hidden}\n");
    swift.push_str(
        r#"@inline(__always)
func sceneTableMask(_ tables: UInt64) -> UInt64 {
    tables == 0 ? ~0 : tables
}
@inline(__always)
func sceneLiveTables(_ header: UnsafePointer<ExactSceneHeader>) -> UInt64 {
    // A delta names only changed tables. Older rows can still raise a node's tier.
    header.pointee.whole != 0 ? sceneTableMask(header.pointee.tables) : ~0
}
@inline(__always)
func sceneApplyHiddenRoots<R: SceneRevision>(
    _ revision: R, _ header: UnsafePointer<ExactSceneHeader>, into hiddenRoots: inout Set<UInt32>
) -> [UInt32] {
    let whole = header.pointee.whole != 0
    let mask = sceneTableMask(header.pointee.tables)
    var changed: [UInt32] = []
    if whole {
        hiddenRoots = []
    } else if !hiddenRoots.isEmpty, mask & (SceneTable.authoredBit | (1 << SceneTable.node.rawValue)) != 0 {
        for r in revision.removals
        where r.table == SceneTable.authored.rawValue || r.table == SceneTable.node.rawValue {
            let id = UInt32(truncatingIfNeeded: r.key)
            if hiddenRoots.remove(id) != nil { changed.append(id) }
        }
    }
    if mask & SceneTable.authoredBit != 0 {
        for r in revision.roles {
            if r.state & sceneHidden != 0 {
                if hiddenRoots.insert(r.node).inserted && !whole { changed.append(r.node) }
            } else if hiddenRoots.remove(r.node) != nil {
                changed.append(r.node)
            }
        }
    }
    guard !changed.isEmpty else { return changed }
    if hiddenRoots.isEmpty {
        hiddenRoots = []
    } else if hiddenRoots.capacity > 32 && hiddenRoots.count * 4 <= hiddenRoots.capacity {
        var compact = Set<UInt32>(minimumCapacity: hiddenRoots.count)
        for id in hiddenRoots { compact.insert(id) }
        hiddenRoots = compact
    }
    return changed
}
@inline(__always)
func sceneNodes(
    _ all: (UnsafeMutablePointer<Int>) -> UnsafePointer<UInt32>?,
    _ node: (UInt32) -> UnsafePointer<ExactSceneNode>?
) -> [ExactSceneNode] {
    var count = 0
    guard let ptr = all(&count), count > 0 else { return [] }
    var out: [ExactSceneNode] = []
    out.reserveCapacity(count)
    for i in 0..<count {
        if let n = node(ptr[i]) { out.append(n.pointee) }
    }
    return out
}
@inline(__always)
func sceneString(_ arena: UnsafeBufferPointer<UInt8>, _ offset: UInt32, _ count: UInt32) -> String {
    guard count > 0 else { return "" }
    let start = Int(offset)
    let bytes = UnsafeBufferPointer(rebasing: arena[start..<(start + Int(count))])
    return String(decoding: bytes, as: UTF8.self)
}
extension ExactSceneNode {
    @inline(__always) var tier: SceneTier { SceneKind(rawValue: kind)!.tier(flags) }
    @inline(__always) var frame: CGRect { CGRect(x: Double(x), y: Double(y), width: Double(width), height: Double(height)) }
}
"#,
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let drawers = list(&table["kinds"])
        .iter()
        .filter(|row| row["uikit_drawer"] == true)
        .map(|row| format!("Kind::{}", s(row)))
        .collect::<Vec<_>>();
    let drawn = if drawers.is_empty() {
        "|_| false".into()
    } else {
        format!(
            "|k| matches!(host, Host::Uikit | Host::Appkit) && matches!(k, {})",
            drawers.join(" | ")
        )
    };
    w!(
        rust,
        r#"
#[cfg(any(exact_apple_canvas, exact_apple_world, test))]
impl Revision {{
    /// Check a revision for a UIKit catalogue whose plan's canvases all have 2D drawers.
    pub fn presentable_with_canvas(&self, host: Host) -> Refusal {{
        self.check_presentation(host, {drawn})
    }}
}}
"#
    );
    rust.push_str(&layout_code);
    codegen_layout::rust_catalogue(&mut rust, "RECORD_LAYOUTS", "crate", rows(), native);
    fs::write(out.join(format!("scene{suffix}.rs")), rust).unwrap();
    if !colours {
        fs::write(out.join(format!("Scene{suffix}.h")), c).unwrap();
        fs::write(out.join(format!("Scene{suffix}.swift")), swift).unwrap();
        fs::write(out.join(format!("SceneAccessibility{suffix}.swift")), access).unwrap();
    }
}
