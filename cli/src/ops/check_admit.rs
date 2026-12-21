//! Target-host plan-admission diagnostics with source ranges for native checks and builds.

use exact_core_plan::AdmissionSite;
use exact_diag::{ids, Applicability, Diagnostic, Fix, Range};
use exact_op::Outcome;
use exact_plan::{bytecode::Instruction, ActionsId, BindingKind, Opcode, Plan};
use exact_schema::{NodeType, PropId, StyleId};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) struct AdmissionContext<'a> {
    pub plan: &'a Plan,
    pub map: &'a contract::SourceMap,
    pub cwd: &'a Path,
    pub host: &'a str,
}

pub(super) type Sites = BTreeMap<String, BTreeSet<AdmissionSite>>;

pub(super) fn read_entry(root: &Path) -> std::io::Result<String> {
    let path = root.join("app.ts").canonicalize()?;
    if !path.starts_with(root) || !path.is_file() {
        return Err(std::io::Error::other(
            "keep app.ts inside the app directory",
        ));
    }
    std::fs::read_to_string(path)
}

/// Desktop checks already compile the module. Mobile and preview checks need
/// only the entry declaration, even on a machine without TypeScript tools.
pub(super) fn app_grants(ctx: &AdmissionContext<'_>) -> Option<Diagnostic> {
    if !matches!(ctx.host, "ios" | "android" | "preview")
        || !exact_core_plan::has_app_sources(ctx.plan)
    {
        return None;
    }
    let root = ctx.map.compiled_app_root();
    let entry = root.join("app.ts");
    if !entry.is_file() {
        return None;
    }
    let file = rel_display(ctx.cwd, &entry.to_string_lossy());
    let source = match read_entry(root) {
        Ok(source) => source,
        Err(e) => return Some(Diagnostic::new(ids::CHECK_FINDING, format!("{file}: {e}"))),
    };
    let error = exact_js_ts_build::check_app_grants(&source).err()?;
    let range = Range::in_text(file, &source, error.range.start, error.range.end);
    Some(
        Diagnostic::new(ids::CHECK_FINDING, error.message)
            .actual("contract-ts-grants")
            .range(range),
    )
}

pub(super) fn check_source_fix(host: &str) -> Fix {
    Fix::command(
        "Check the source for this host",
        Applicability::None,
        ["exact", "check", host, "--json"],
    )
}

pub(super) fn source_finding(host: &str, message: String) -> Outcome {
    Outcome::refused(vec![
        Diagnostic::new(ids::CHECK_FINDING, message).fix(check_source_fix(host))
    ])
}

/// A target may supply a more specific repair for the same binding.
fn binding_repair(key: &str) -> Option<&'static str> {
    Some(match key {
        "style.field_sizing" => "Omit `field-sizing`. For a fixed-height textarea set `rows` to the desired line count.",
        "value.style.control_size" => exact_apple_tool::admit::CONTROL_SIZE_HINT,
        "style.control_size" => "Omit `-exact-control-size` to use the default size for this control.",
        "prop.wakelock" => "Omit `wakelock`. This target cannot keep the screen awake on request.",
        "prop.orientationlock" => "Omit `orientationlock`. This target cannot change the orientation policy for a mounted view.",
        _ => return exact_core_plan::lists::repair_for(key),
    })
}

/// Remove only the computed bindings for which UIKit gives a specific repair.
pub(super) fn prefer_style_refusals(
    missing: &mut BTreeMap<String, usize>,
    sites: &mut Sites,
    refusals: &[exact_apple_tool::IosAdmissionRefusal],
) {
    const KEY: &str = "style-binding.computed";
    let (Some(count), Some(ids)) = (missing.get_mut(KEY), sites.get_mut(KEY)) else {
        return;
    };
    let bindings = refusals
        .iter()
        .filter(|r| r.key.as_deref().and_then(host_style).is_some())
        .filter_map(|r| r.binding);
    for id in bindings {
        if ids.remove(&AdmissionSite::Binding(id)) {
            *count -= 1;
        }
    }
    if *count == 0 {
        missing.remove(KEY);
    }
}

fn ios_module_refusal(
    plan: &Plan,
    ids: &BTreeSet<AdmissionSite>,
    ranges: Vec<Range>,
) -> Diagnostic {
    let mut calls = BTreeSet::new();
    for row in &plan.modules {
        let source = plan.sources[row.source.0 as usize].name;
        if ids.contains(&AdmissionSite::ModuleSource(source)) {
            let (name, package) = (plan.str(row.declared), plan.str(row.package));
            calls.insert(format!("`{name}` from `{package}`"));
        }
    }
    let calls = calls.into_iter().collect::<Vec<_>>().join(", ");
    let repair = "Create an app-owned module with `exact module new <slug>`. Implement the operation in `modules/<slug>/ios/` and import it from `local/<slug>`.";
    let message = format!(
        "The iOS host has no linked provider for {calls}. Grants cannot add a provider. {repair}"
    );
    host_finding(
        message,
        Some("modules.send".into()),
        Some(repair.into()),
        ranges,
    )
    .fix(super::help::step(
        "module",
        "Show how to create an app-owned module",
    ))
}

fn module_consequence(
    plan: &Plan,
    key: &str,
    sites: &Sites,
    refused: &BTreeSet<AdmissionSite>,
) -> bool {
    let missing = |name| refused.contains(&AdmissionSite::ModuleSource(name));
    // A completion can also belong to a resource. Keep mixed findings independent.
    if matches!(key, "send.modules" | "completion.modules") {
        return sites.get(key).is_some_and(|uses| {
            uses.iter()
                .all(|site| matches!(site, AdmissionSite::Send(name) if missing(*name)))
        });
    }
    key.strip_prefix("command.")
        .and_then(|name| plan.module_named(name))
        .is_some_and(|row| missing(plan.sources[row.source.0 as usize].name))
}

fn occurrences(n: usize) -> String {
    let plural = if n == 1 { "" } else { "s" };
    format!("{n} occurrence{plural}")
}

fn push_percentage_repair(
    ctx: &AdmissionContext<'_>,
    key: &str,
    repair: contract::percentages::Repair,
    findings: &mut Vec<Diagnostic>,
) {
    let (hint, mut ranges) = repair.advice();
    for r in &mut ranges {
        let file = ctx.map.compiled_app_root().join(&r.file);
        r.file = rel_display(ctx.cwd, &file.to_string_lossy());
    }
    let host = ctx.host;
    let uses = occurrences(ranges.len().max(1));
    let message = format!("The percentage is too precise for `{host}` ({uses}). {hint}");
    let mut finding = host_finding(message, Some(key.to_owned()), Some(hint), ranges);
    // Literal shorthands have a separate capability key for each side.
    if let Some(root) = findings.iter_mut().find(|d| {
        d.range.is_some()
            && d.range == finding.range
            && d.related
                .iter()
                .map(|r| &r.range)
                .eq(finding.related.iter().map(|r| &r.range))
            && d.expected == finding.expected
    }) {
        finding.message = format!("The same declaration also sets `{key}`.");
        finding.expected = None;
        root.consequences.push(finding);
    } else {
        findings.push(finding);
    }
}

/// Emit ranged per-construct diagnostics for a `core-plan` admission refusal.
pub(super) fn push_admission_missing(
    ctx: &AdmissionContext<'_>,
    missing: &BTreeMap<String, usize>,
    admission_sites: &Sites,
    guidance_for: impl Fn(&str) -> Option<String>,
    findings: &mut Vec<Diagnostic>,
) {
    let sources: BTreeMap<&Path, &str> = ctx.map.compiled_sources().collect();
    let mut module = admission_sites
        .get("modules.send")
        .filter(|_| ctx.host == "ios" && missing.contains_key("modules.send"))
        .map(|ids| {
            let ranges = mapped_ranges(ctx, &sources, ids, false);
            (ids, ios_module_refusal(ctx.plan, ids, ranges))
        });
    for (key, &total) in missing {
        let mut count = total;
        if key == "modules.send" && module.is_some() {
            continue;
        }
        let host = ctx.host;
        let mut sites = admission_sites.get(key);
        let remaining;
        if let Some(ids) = sites.filter(|_| contract::percentages::applies(key)) {
            if let Some(repair) = contract::percentages::repair(ctx.plan, ctx.map, ids) {
                count -= repair.covered.len();
                remaining = ids - &repair.covered;
                push_percentage_repair(ctx, key, repair, findings);
                if count == 0 {
                    continue;
                }
                sites = Some(&remaining);
            }
        }
        let ranges = match sites {
            Some(ids) => mapped_ranges(ctx, &sources, ids, false),
            None => ranges_for_key(ctx, &sources, key),
        };
        let uses = occurrences(count);
        let (msg, hint) = if host == "ios" && key == "handlers.event.paste" {
            let repair = r#"Use `input` or `change` to read the updated field value, including pasted text. For attachments from Files, use a separate image picker (`input type="file" accept="image/*" change=picked`)."#;
            let message = format!("iOS does not support `paste=` handlers ({uses}). {repair}");
            (message, Some(repair.into()))
        } else {
            let hint = if key == "regions.container"
                && !ranges.is_empty()
                && !admission_sites.contains_key(key)
            {
                Some("Wrap the root `svg` in a `column`. The conditional selects whole drawings and needs a stable parent.".into())
            } else {
                guidance_for(key).or_else(|| binding_repair(key).map(String::from))
            };
            let mut msg = format!("{host} host does not admit `{key}` ({uses})");
            if let Some(h) = &hint {
                msg.push_str("; fix: ");
                msg.push_str(h);
            }
            (msg, hint)
        };
        let finding = host_finding(msg, Some(key.clone()), hint, ranges);
        if let Some((ids, root)) = &mut module {
            if module_consequence(ctx.plan, key, admission_sites, ids) {
                root.consequences.push(finding);
                continue;
            }
        }
        findings.push(finding);
    }
    if let Some((_, root)) = module {
        findings.push(root);
    }
}

pub(super) fn host_finding(
    message: String,
    key: Option<String>,
    hint: Option<String>,
    mut ranges: Vec<Range>,
) -> Diagnostic {
    let mut diag = Diagnostic::new(ids::CHECK_FINDING, message);
    diag.actual = key;
    diag.expected = hint;
    // Compare the displayed paths so a Windows prefix cannot change the primary site.
    ranges.sort_unstable_by(|x, y| (&x.file, x.start, x.end).cmp(&(&y.file, y.start, y.end)));
    let mut ranges = ranges.into_iter();
    if let Some(range) = ranges.next() {
        diag = diag.range(range);
        for range in ranges {
            let key = diag.actual.as_deref().unwrap_or("this construct");
            let note = format!("Another authored use of `{key}`.");
            diag = diag.related(range, note);
        }
    }
    diag
}

pub(super) fn refusal_ranges(
    ctx: &AdmissionContext<'_>,
    key: Option<&str>,
    sites: &BTreeSet<AdmissionSite>,
) -> Vec<Range> {
    let sources = ctx.map.compiled_sources().collect();
    if sites.is_empty() {
        return key
            .map(|key| ranges_for_key(ctx, &sources, key))
            .unwrap_or_default();
    }
    let values = key.is_some_and(|k| k.starts_with("host.android.paint."));
    mapped_ranges(ctx, &sources, sites, values)
}

fn host_style_range(
    ctx: &AdmissionContext<'_>,
    sources: &BTreeMap<&Path, &str>,
    index: usize,
    name: &str,
) -> Option<Range> {
    let (kind, id) = style_id_by_key(name)
        .map(|id| (BindingKind::Style, id as u16))
        .or_else(|| prop_id_by_key(name).map(|id| (BindingKind::Prop, id)))?;
    let (file, span) = ctx
        .map
        .binding_source(index, kind, id)
        .or_else(|| ctx.map.node(index).map(|(file, (start, _))| (file, start)))?;
    span_to_range(ctx.cwd, sources, file, span)
}

fn host_style(key: &str) -> Option<(usize, &str)> {
    let (index, name) = key.strip_prefix("host.ios.node.")?.split_once(".style.")?;
    Some((index.parse().ok()?, name))
}

/// UIKit and the engine can reject the same authored style independently.
pub(super) fn reported_host_style(
    previous: &[Diagnostic],
    key: Option<&str>,
    ranges: &[Range],
) -> bool {
    let Some((_, name)) = key.and_then(host_style) else {
        return false;
    };
    let [range] = ranges else { return false };
    previous.iter().any(|diag| {
        let key = diag.actual.as_deref().unwrap_or("");
        key.strip_prefix("value.")
            .unwrap_or(key)
            .strip_prefix("style.")
            == Some(name)
            && (diag.range.as_ref() == Some(range)
                || diag.related.iter().any(|loc| &loc.range == range))
    })
}

fn ranges_for_key(
    ctx: &AdmissionContext<'_>,
    sources: &BTreeMap<&Path, &str>,
    key: &str,
) -> Vec<Range> {
    let to_range = |(file, span)| span_to_range(ctx.cwd, sources, file, span);
    if key == "host.macos.collection" {
        let Some(mut range) = exact_apple_tool::build::collection_declaration_range(ctx.map) else {
            return Vec::new();
        };
        range.file = rel_display(ctx.cwd, &range.file);
        return vec![range];
    }
    if key == "table.tools" {
        return ctx.map.tool_names().filter_map(to_range).collect();
    }
    if matches!(key, "stdlib.t" | "table.texts") {
        return ctx.map.translation_calls().filter_map(to_range).collect();
    }
    if matches!(key, "header.locale" | "table.locales") {
        let directory = ctx.map.compiled_app_root().join("strings");
        return ctx
            .plan
            .locales
            .iter()
            .map(|table| {
                // The catalog filename declares the locale, including for a data-only catalog.
                let path = directory.join(format!("{}.json", ctx.plan.str(table.name)));
                let file = rel_display(ctx.cwd, &path.to_string_lossy());
                Range::in_text(&file, "", 0, 0)
            })
            .collect();
    }
    if let Some((index, name)) = host_style(key) {
        return host_style_range(ctx, sources, index, name)
            .into_iter()
            .collect();
    }
    if let Some(name) = key.strip_prefix("command.") {
        let command = |ins: Instruction, id| {
            let called = ctx.plan.str(id);
            ins.op == Opcode::Command
                && match name {
                    "openURL.reply" => called == "openURL" && ins.args[1] == 2,
                    _ => called == name,
                }
        };
        let sites = if name == "copyText" && ctx.plan.module_named(name).is_none() {
            call_sites(
                ctx,
                exact_core_plan::native_action_entries(ctx.plan),
                |ins, id| {
                    ins.op == Opcode::Command
                        && exact_core_plan::clipboard_command(ctx.plan, ctx.plan.str(id))
                },
            )
        } else {
            call_sites(ctx, all_actions(ctx.plan), command)
        };
        return sites.into_iter().filter_map(to_range).collect();
    }
    let field = key.strip_prefix("value.").unwrap_or(key);
    let binding = field
        .strip_prefix("style.")
        .and_then(style_id_by_key)
        .map(|id| (BindingKind::Style, id as u16))
        .or_else(|| prop_id_by_key(field.strip_prefix("prop.")?).map(|id| (BindingKind::Prop, id)));
    if let Some((kind, wire)) = binding {
        let ids = ctx
            .plan
            .bindings
            .iter()
            .enumerate()
            .filter(|(_, b)| b.kind == kind && b.id == wire)
            .map(|(idx, _)| AdmissionSite::Binding(exact_plan::BindingsId(idx as u32)))
            .collect();
        return mapped_ranges(ctx, sources, &ids, false);
    }
    let event_name = key.strip_prefix("handlers.event.");
    let node_name = key.strip_prefix("node.");
    let sites = ctx
        .plan
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(idx, node)| {
            let start = || ctx.map.node(idx).map(|(file, (span, _))| (file, span));
            // A direct conditional can lift the root SVG into one drawing per arm.
            if key == "regions.container" {
                let region = ctx.plan.region(ctx.plan.arm(node.arm?).region);
                return (node.parent.is_none()
                    && region.parent.is_none()
                    && node.node_type == NodeType::Svg as u8)
                    .then(start)
                    .flatten();
            }
            if let Some(name) = event_name {
                let event = node
                    .handlers
                    .iter()
                    .map(|id| ctx.plan.handler(id).event)
                    .find(|event| format!("{event:?}").eq_ignore_ascii_case(name))?;
                ctx.map.handler_source(idx, event).or_else(start)
            } else {
                let name = node_name?;
                NodeType::from_wire(node.node_type)
                    .filter(|ty| ty.name().eq_ignore_ascii_case(name))?;
                start()
            }
        })
        .collect::<BTreeSet<_>>();
    sites.into_iter().filter_map(to_range).collect()
}

fn all_actions(plan: &Plan) -> impl Iterator<Item = ActionsId> {
    (0..plan.actions.len() as u32).map(ActionsId)
}

fn call_sites<'a>(
    ctx: &'a AdmissionContext<'_>,
    actions: impl Iterator<Item = ActionsId>,
    matches: impl Fn(Instruction, exact_plan::StrId) -> bool,
) -> BTreeSet<(&'a Path, contract_syntax::Span)> {
    let mut sites = BTreeSet::new();
    for id in actions {
        let action = ctx.plan.action(id);
        for op in exact_plan::bytecode::instructions(ctx.plan.code(action.body)).flatten() {
            let name = match op.op {
                Opcode::Command => op.args[0],
                Opcode::Send => op.args[1],
                _ => continue,
            };
            if matches(op, exact_plan::StrId(name as u32)) {
                sites.extend(ctx.map.command(id, op.pc));
            }
        }
    }
    sites
}

fn mapped_ranges(
    ctx: &AdmissionContext<'_>,
    sources: &BTreeMap<&Path, &str>,
    ids: &BTreeSet<AdmissionSite>,
    values: bool,
) -> Vec<Range> {
    let mut sites = BTreeSet::new();
    let node_source = |index| ctx.map.node(index).map(|(file, (span, _))| (file, span));
    let binding_source = |index: usize, id| {
        let binding = ctx.plan.binding(id);
        ctx.map
            .binding_source(index, binding.kind, binding.id)
            .or_else(|| node_source(index))
    };
    for row in ids {
        match row {
            AdmissionSite::Node(node) => sites.extend(node_source(node.0 as usize)),
            AdmissionSite::Handler(node, handler) => sites.extend(
                ctx.map
                    .handler_source(node.0 as usize, ctx.plan.handler(*handler).event)
                    .or_else(|| node_source(node.0 as usize)),
            ),
            AdmissionSite::ModuleSource(_) | AdmissionSite::Send(_) => {}
            AdmissionSite::Resource(id) => sites.extend(ctx.map.resource_source(*id)),
            AdmissionSite::NodeBinding(node, id) => {
                sites.extend(binding_source(node.0 as usize, *id))
            }
            AdmissionSite::Binding(_) => {}
        }
    }
    if ids
        .iter()
        .any(|row| matches!(row, AdmissionSite::ModuleSource(_) | AdmissionSite::Send(_)))
    {
        sites.extend(call_sites(ctx, all_actions(ctx.plan), |ins, name| {
            ids.contains(&AdmissionSite::ModuleSource(name))
                || (ins.op == Opcode::Send && ids.contains(&AdmissionSite::Send(name)))
        }));
        for (index, resource) in ctx.plan.resources.iter().enumerate() {
            if ids.contains(&AdmissionSite::ModuleSource(resource.source)) {
                sites.extend(
                    ctx.map
                        .resource_source(exact_plan::ResourcesId(index as u32)),
                );
            }
        }
    }
    if ids
        .iter()
        .any(|row| matches!(row, AdmissionSite::Binding(_)))
    {
        for (idx, node) in ctx.plan.nodes.iter().enumerate() {
            for id in node
                .bindings
                .iter()
                .filter(|id| ids.contains(&AdmissionSite::Binding(*id)))
            {
                sites.extend(binding_source(idx, id));
            }
        }
    }
    sites
        .into_iter()
        .filter_map(|(file, span)| {
            if values {
                let display = rel_display(ctx.cwd, &file.to_string_lossy());
                if let Some(range) = ctx.map.attribute_value_range(span, &display) {
                    return Some(range);
                }
            }
            span_to_range(ctx.cwd, sources, file, span)
        })
        .collect()
}

fn style_id_by_key(name: &str) -> Option<StyleId> {
    let kebab = name.replace('_', "-");
    StyleId::ALL.iter().copied().find(|id| {
        let s = id.name();
        s == name || s == kebab || s.trim_start_matches('-') == kebab
    })
}

pub(super) fn rel_display(cwd: &Path, file: &str) -> String {
    let relative = |path: &Path, dir: &Path| {
        let rel = path.strip_prefix(dir).ok()?;
        Some(
            rel.to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/"),
        )
    };
    let path = Path::new(file);
    relative(path, cwd)
        .or_else(|| relative(&path.canonicalize().ok()?, &cwd.canonicalize().ok()?))
        .unwrap_or_else(|| file.to_string())
}

fn span_to_range(
    cwd: &Path,
    sources: &BTreeMap<&Path, &str>,
    file: &Path,
    span: contract_syntax::Span,
) -> Option<Range> {
    let text = sources.get(file).copied()?;
    let (start, end) = contract::edits::span_byte_range(text, span)?;
    let display = rel_display(cwd, &file.to_string_lossy());
    Some(Range::in_text(&display, text, start, end))
}

fn prop_id_by_key(name: &str) -> Option<u16> {
    PropId::ALL
        .iter()
        .find(|id| id.name().eq_ignore_ascii_case(name))
        .map(|&id| id as u16)
}
