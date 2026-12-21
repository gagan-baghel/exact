use crate::{node_module_pkg, AdmitCounts, BuildError};
use exact_js_admit::{Bundle, GrantedCapabilities, ModuleOrigin};
use exact_js_prelude::check_forbidden_globals;

use oxc_allocator::Allocator;
use oxc_ast::ast::{ExportNamedDeclaration, Expression, Statement};
use oxc_parser::Parser;
use oxc_span::SourceType;
use serde::de::{Deserializer, SeqAccess, Visitor};
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::ops::Range;

fn malformed_map() -> BuildError {
    crate::bundle_error("invalid source map for the immediate bundler inputs")
}

const B64_LUT: [i8; 128] = {
    let mut table = [-1i8; 128];
    let mut i = 0u8;
    while i < 26 {
        table[(b'A' + i) as usize] = i as i8;
        table[(b'a' + i) as usize] = (i + 26) as i8;
        i += 1;
    }
    let mut d = 0u8;
    while d < 10 {
        table[(b'0' + d) as usize] = (d + 52) as i8;
        d += 1;
    }
    table[b'+' as usize] = 62;
    table[b'/' as usize] = 63;
    table
};

fn decode_segment(segment: &str, offsets: &mut [i64; 5]) -> Option<usize> {
    let (mut value, mut shift, mut field) = (0i64, 0, 0);
    for byte in segment.bytes() {
        if byte >= 128 {
            return None;
        }
        let digit = B64_LUT[byte as usize];
        if digit < 0 {
            return None;
        }
        let digit = i64::from(digit);
        if shift > 30 {
            return None;
        }
        value |= (digit & 31) << shift;
        shift += 5;
        if digit & 32 == 0 {
            let n = value >> 1;
            let delta = if value & 1 == 0 { n } else { -n };
            let offset = offsets.get_mut(field)?;
            *offset = offset.checked_add(delta)?;
            if !(0..i64::from(u32::MAX)).contains(offset) || (field == 0 && delta < 0) {
                return None;
            }
            field += 1;
            value = 0;
            shift = 0;
        }
    }
    (shift == 0 && matches!(field, 1 | 4 | 5)).then_some(field)
}

struct StrIgnored;

impl<'de> Deserialize<'de> for StrIgnored {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct StrVisitor;
        impl<'de> Visitor<'de> for StrVisitor {
            type Value = StrIgnored;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string")
            }
            fn visit_str<E: serde::de::Error>(self, _: &str) -> Result<Self::Value, E> {
                Ok(StrIgnored)
            }
        }
        deserializer.deserialize_str(StrVisitor)
    }
}

fn deserialize_string_seq_len<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<usize, D::Error> {
    struct LenVisitor;
    impl<'de> Visitor<'de> for LenVisitor {
        type Value = usize;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a sequence of strings")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut count = 0usize;
            while seq.next_element::<StrIgnored>()?.is_some() {
                count += 1;
            }
            Ok(count)
        }
    }
    deserializer.deserialize_seq(LenVisitor)
}

#[derive(Deserialize)]
#[serde(transparent)]
struct SourcePath<'a>(#[serde(borrow)] Cow<'a, str>);

#[derive(Deserialize)]
struct SourceMap<'a> {
    version: u8,
    #[serde(borrow)]
    sources: Vec<SourcePath<'a>>,
    #[serde(
        default,
        rename = "names",
        deserialize_with = "deserialize_string_seq_len"
    )]
    names_len: usize,
    #[serde(borrow)]
    mappings: Cow<'a, str>,
}

struct DecodedOrigins<'a> {
    origins: Vec<ModuleOrigin>,
    sources: Vec<SourcePath<'a>>,
    /// Per-line `(source_idx, line, col)` populated lazily into `Location` only on error.
    locs: Vec<Option<(u32, u32, u32)>>,
}

impl DecodedOrigins<'_> {
    fn location(&self, line_idx: usize) -> Option<crate::Location> {
        let (src_idx, line, col) = (*self.locs.get(line_idx)?)?;
        let file = self.sources.get(src_idx as usize)?;
        Some(crate::Location {
            file: std::path::PathBuf::from(file.0.as_ref()),
            line,
            col,
        })
    }
}

fn decode_line_origins_compact<'a>(
    map: &'a str,
    lines: &[&str],
    inputs: &[&str],
) -> Result<DecodedOrigins<'a>, BuildError> {
    use ModuleOrigin::{AppAuthored, NodeModules};
    let map: SourceMap<'a> = serde_json::from_str(map).map_err(|_| malformed_map())?;
    if map.version != 3 {
        return Err(malformed_map());
    }
    let mut input_map = HashMap::with_capacity(inputs.len());
    for &path in inputs {
        let origin = if node_module_pkg(path).is_some() {
            NodeModules
        } else {
            AppAuthored
        };
        input_map.insert(path, origin);
    }
    let mut origins = Vec::with_capacity(map.sources.len());
    for path in &map.sources {
        origins.push(*input_map.get(path.0.as_ref()).ok_or_else(malformed_map)?);
    }
    let mut hints = vec![None; lines.len()];
    let mut locs: Vec<Option<(u32, u32, u32)>> = vec![None; lines.len()];
    let mut offsets = [0; 5];
    for (line, segments) in map.mappings.split(';').enumerate() {
        if segments.is_empty() {
            continue;
        }
        let hint = hints.get_mut(line).ok_or_else(malformed_map)?;
        offsets[0] = 0;
        for segment in segments.split(',') {
            let fields = decode_segment(segment, &mut offsets).ok_or_else(malformed_map)?;
            let origin = if fields == 1 {
                AppAuthored
            } else {
                *origins.get(offsets[1] as usize).ok_or_else(malformed_map)?
            };
            if fields == 5 && (offsets[4] as usize) >= map.names_len {
                return Err(malformed_map());
            }
            if *hint != Some(AppAuthored) {
                *hint = Some(origin);
            }
            if fields >= 4 && locs[line].is_none() {
                locs[line] = Some((
                    offsets[1] as u32,
                    (offsets[2] as u32) + 1,
                    (offsets[3] as u32) + 1,
                ));
            }
        }
    }
    let mut resolved = Vec::with_capacity(lines.len());
    let mut prev = AppAuthored;
    let mut idx = 0;
    while idx < lines.len() {
        if let Some(origin) = hints[idx] {
            prev = origin;
            resolved.push(prev);
            idx += 1;
        } else if !lines[idx].trim().is_empty() || prev != NodeModules {
            prev = AppAuthored;
            resolved.push(AppAuthored);
            idx += 1;
        } else {
            let mut j = idx + 1;
            while j < lines.len() && hints[j].is_none() && lines[j].trim().is_empty() {
                j += 1;
            }
            let next_origin = if j < lines.len() {
                hints[j].unwrap_or(AppAuthored)
            } else {
                AppAuthored
            };
            prev = next_origin;
            resolved.resize(j, next_origin);
            idx = j;
        }
    }
    Ok(DecodedOrigins {
        origins: resolved,
        sources: map.sources,
        locs,
    })
}

#[cfg(test)]
fn decode_line_origins(
    map: &str,
    lines: &[&str],
    inputs: &[&str],
) -> Result<(Vec<ModuleOrigin>, Vec<Option<crate::Location>>), BuildError> {
    let decoded = decode_line_origins_compact(map, lines, inputs)?;
    let locs = (0..decoded.locs.len())
        .map(|i| decoded.location(i))
        .collect();
    Ok((decoded.origins, locs))
}

pub fn admit_bundle_with_origins(
    raw: &str,
    map: &str,
    inputs: &[&str],
    grants: GrantedCapabilities,
) -> Result<(String, bool, AdmitCounts), BuildError> {
    let (text, intl, counts) = admit(raw, map, inputs, grants, &Default::default())?;
    Ok((text, intl.used, counts))
}

// The bundler emits its helpers before the first mapped line. Only name a
// helper when its declaration encloses the refusal in that unmapped prefix.
fn generated_helper(prefix: &str, byte: usize) -> Option<String> {
    if byte >= prefix.len() {
        return None;
    }
    let arena = Allocator::default();
    let parsed = Parser::new(&arena, prefix, SourceType::mjs()).parse();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    for stmt in &parsed.program.body {
        let Statement::VariableDeclaration(vars) = stmt else {
            continue;
        };
        for decl in &vars.declarations {
            if (decl.span.start as usize..decl.span.end as usize).contains(&byte)
                && decl.init.as_ref().is_some_and(Expression::is_function)
            {
                let name = &decl.id.get_binding_identifier()?.name;
                return name
                    .starts_with("__")
                    .then(|| format!("generated helper `{name}`"));
            }
        }
    }
    None
}

struct Intl {
    used: bool,
    native_error: Option<BuildError>,
}

fn admit(
    bundle_mjs: &str,
    sourcemap_json: &str,
    immediate_inputs: &[&str],
    grants: GrantedCapabilities,
    mounts: &crate::snapshot::SourceMounts,
) -> Result<(String, Intl, AdmitCounts), BuildError> {
    let lines: Vec<&str> = bundle_mjs.split_inclusive('\n').collect();
    let decoded = decode_line_origins_compact(sourcemap_json, &lines, immediate_inputs)?;
    let origins = &decoded.origins;
    let mut counts = AdmitCounts {
        sourcemap_lines: lines.len(),
        ..Default::default()
    };
    let mut out = String::with_capacity(bundle_mjs.len());
    let bundle = Bundle::new(bundle_mjs);
    let (mut i, mut byte_off) = (0, 0);
    let raw_fail = |origin, f: &exact_js_admit::Finding, base: usize| {
        let l = base + f.line.max(1);
        let mut loc = decoded.location(l.saturating_sub(1));
        if let Some(src) = &mut loc {
            if let Some((path, _)) = mounts.resolve(&src.file) {
                src.file = path;
            }
        }
        let where_str = match &loc {
            Some(src) => format!(
                "{}:{}:{} (bundle line {l})",
                src.file.display(),
                src.line,
                src.col
            ),
            None => format!("bundle line {l}"),
        };
        let helper = if base == 0 && loc.is_none() {
            let end = lines
                .iter()
                .zip(&decoded.locs)
                .take_while(|(_, loc)| loc.is_none())
                .map(|(line, _)| line.len())
                .sum::<usize>();
            generated_helper(&bundle_mjs[..end], f.byte_start)
        } else {
            None
        };
        let hint = if f.symbol == "[<dynamic>]" && helper.is_none() {
            "; use `switch`/`if` or `Map.get(...)` instead of dynamic object key indexing (`obj[key]`), or `.at(i)` for array lookup"
        } else {
            ""
        };
        let tag = match origin {
            ModuleOrigin::NodeModules => loc
                .as_ref()
                .and_then(|src| node_module_pkg(src.file.to_str()?))
                .map_or_else(|| "node_modules".into(), |pkg| format!("package `{pkg}`")),
            ModuleOrigin::AppAuthored => helper.unwrap_or_else(|| "app".into()),
        };
        let msg = format!(
            "JS admission refused `{}` in {tag} at {where_str}: {}{hint}",
            f.symbol, f.reason
        );
        let mut err = BuildError::new("contract-ts-admission", msg);
        err.location = loc;
        err
    };
    while i < lines.len() {
        let (origin, start_line, start_byte) = (origins[i], i, byte_off);
        while i < lines.len() && origins[i] == origin {
            byte_off += lines[i].len();
            i += 1;
        }
        counts.admit_segments += 1;
        counts.admit_bytes += byte_off - start_byte;
        let (admitted, _) = bundle
            .admit_segment(start_byte..byte_off, origin, grants)
            .map_err(|rep| raw_fail(origin, &rep.findings[0], start_line))?;
        out.push_str(&admitted);
    }
    counts.prelude_bytes = out.len();
    check_forbidden_globals(&out)
        .map_err(|f| BuildError::new("contract-ts-admission", format!("bundle refused: {f}")))?;
    counts.intl_bytes = bundle_mjs.len();
    let (used, required) = bundle.intl();
    let native_error = required.map(|f| raw_fail(origins[f.line - 1], f, 0));
    Ok((out, Intl { used, native_error }, counts))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportClause {
    pub range: Range<usize>,
    /// (Exported name, local binding), in clause order.
    pub bindings: Vec<(String, String)>,
}

/// Admitted module bytes and their structurally verified export clause.
///
/// ```compile_fail
/// use exact_js_ts_build::BundleSource;
/// let _ = BundleSource::verify(String::new(), None);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleSource {
    text: String,
    pub(super) native_error: Option<BuildError>,
    export: Option<ExportClause>,
}

impl BundleSource {
    /// Verify the byte range accompanying a formatted bundle before lowering it.
    fn verify(text: String, range: Option<Range<usize>>) -> Result<Self, BuildError> {
        let export = read_export(&text)?;
        if export.as_ref().map(|clause| &clause.range) != range.as_ref() {
            return Err(export_range_error());
        }
        Self::from_parsed(text, export)
    }

    fn from_parsed(text: String, export: Option<ExportClause>) -> Result<Self, BuildError> {
        if let Some(clause) = &export {
            let slice = &text[clause.range.clone()];
            let parsed = read_export(slice)?;
            if !parsed.is_some_and(|parsed| {
                parsed.range == (0..slice.len()) && parsed.bindings == clause.bindings
            }) {
                return Err(export_range_error());
            }
        }
        Ok(Self {
            text,
            export,
            native_error: None,
        })
    }

    pub fn export(&self) -> Option<&ExportClause> {
        self.export.as_ref()
    }
}

impl std::ops::Deref for BundleSource {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

fn export_range_error() -> BuildError {
    crate::bundle_error("export range must name the parsed export clause; rebuild app.ts")
}

fn describe_export(export: &ExportNamedDeclaration<'_>) -> ExportClause {
    ExportClause {
        range: export.span.start as usize..export.span.end as usize,
        bindings: export
            .specifiers
            .iter()
            .map(|spec| (spec.exported.name().into(), spec.local.name().into()))
            .collect(),
    }
}

fn read_export(bundle: &str) -> Result<Option<ExportClause>, BuildError> {
    let arena = Allocator::default();
    let parsed = Parser::new(&arena, bundle, SourceType::mjs()).parse();
    if let Some(error) = parsed.diagnostics.first() {
        return Err(crate::bundle_error(format!(
            "invalid admitted module: {}",
            error.message
        )));
    }
    let mut exports = parsed.program.body.iter().filter_map(|stmt| match stmt {
        Statement::ExportNamedDeclaration(export) => Some(export.as_ref()),
        _ => None,
    });
    let export = exports.next();
    if exports.next().is_some() {
        return Err(export_range_error());
    }
    Ok(export.map(describe_export))
}

// the bundle has already passed origin checks. retain only locations that
// survived admission unchanged, before the reformatted export clause.
pub(super) fn private_map(
    raw: &str,
    bundle: &BundleSource,
    map: &str,
) -> Result<String, BuildError> {
    let body = &bundle[..bundle.export().map_or(bundle.len(), |e| e.range.start)];
    let original = if raw.starts_with(body) {
        body
    } else {
        &raw[..read_export(raw)?.map_or(raw.len(), |e| e.range.start)]
    };
    if original.lines().count() != body.lines().count() {
        return Err(crate::bundle_error(
            "cannot map lines moved during admission; omit --map or --map-detail to build without symbols",
        ));
    }
    let mut map: crate::SourceMap = serde_json::from_str(map).map_err(|_| malformed_map())?;
    let mut mappings = String::with_capacity(map.mappings.len());
    let mut input = [0; 5];
    let mut emitted = [0; 5];
    for (line, ((before, after), segments)) in original
        .lines()
        .zip(body.lines())
        .zip(map.mappings.split(';'))
        .enumerate()
    {
        if line > 0 {
            mappings.push(';');
        }
        // only generated columns reset per line. rebase other deltas after a skipped line.
        input[0] = 0;
        emitted[0] = 0;
        for (i, segment) in segments.split(',').filter(|s| !s.is_empty()).enumerate() {
            let fields = decode_segment(segment, &mut input).ok_or_else(malformed_map)?;
            if before != after {
                continue;
            }
            if i > 0 {
                mappings.push(',');
            }
            for field in 0..fields {
                crate::maps::push_delta(&mut mappings, input[field] - emitted[field]);
                emitted[field] = input[field];
            }
        }
    }
    map.mappings = mappings;
    serde_json::to_string(&map).map_err(|_| malformed_map())
}

fn format_clause(original: &str) -> String {
    let mut clause = String::with_capacity(original.len());
    for (idx, word) in original.split_whitespace().enumerate() {
        if idx > 0 {
            clause.push(' ');
        }
        clause.push_str(word);
    }
    clause
}

pub(super) fn formatted_len(raw: &str) -> Result<usize, BuildError> {
    let Some(export) = read_export(raw)? else {
        return Ok(raw.len());
    };
    let original = &raw[export.range];
    Ok(raw.len() - original.len() + format_clause(original).len())
}

fn format_exports(mut bundle: String) -> Result<BundleSource, BuildError> {
    let Some(export) = read_export(&bundle)? else {
        return BundleSource::from_parsed(bundle, None);
    };
    let original = &bundle[export.range.clone()];
    let clause = format_clause(original);
    if clause == original {
        return BundleSource::from_parsed(bundle, Some(export));
    }
    let start = export.range.start;
    bundle.replace_range(export.range, &clause);
    BundleSource::verify(bundle, Some(start..start + clause.len()))
}

pub(crate) fn admit_and_format(
    raw: &str,
    map: &str,
    inputs: &[&str],
    grants: GrantedCapabilities,
    mounts: &crate::snapshot::SourceMounts,
) -> Result<(BundleSource, bool, AdmitCounts), BuildError> {
    let (bundle, intl, counts) = admit(raw, map, inputs, grants, mounts)?;
    let mut source = format_exports(bundle)?;
    source.native_error = intl.native_error;
    Ok((source, intl.used, counts))
}

#[cfg(test)]
#[path = "admit_tests.rs"]
mod tests;
