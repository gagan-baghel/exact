//! Admission of the tables, bindings and nodes selected by a product.
use super::*;
use crate::sites::{node_bindings, BindingKey};

mod resources;
mod selected;

pub(super) const PAGE: usize = u16::MAX as usize + 1;

pub(super) fn inspect_rows<const DATA: bool, const SELECT: u32>(
    p: &Plan,
    lookup: impl Fn(&str) -> Option<Lower>,
    target: AdmissionHost,
    scan: &mut code::Scan,
    links: Links,
    mut site: impl FnMut(AdmissionSite, &str),
) -> Result<Admission, String> {
    use alloc::collections::{BTreeMap, BTreeSet};
    use exact_core::style_ir::StylePropId as P;
    use exact_core::vm::KeyTable;
    use exact_plan::{BindingsId, Code, EventKind as E, NodesId, ResourcesId, StrId};
    use vocab::{NodeType, PropId, StyleId};
    use AdmissionHost::{AndroidCanvas, AppKit, UIKit};
    #[cfg(exact_native)]
    let native_tables = links.native.map_or(0, |unit| unit.mask());
    let host = target.presenter();
    let preview = links.preview(host);
    let controls = || SELECT & links.property_mask & CONTROLS != 0;
    let styled = SELECT & STYLE_MASK != 0;
    let (styles, clips) = (links.styles.filter(|_| styled), links.clips);
    let uikit = native_tables::uikit_scene(host, links.style_column);
    let apple = uikit || host == AppKit;
    let words = SELECT & PROPERTY_WORDS != 0;
    let commands = SELECT & HOST_COMMANDS != 0;
    let one_way_url = commands && url_opener(host, apple, preview);
    let mut a = Admission::default();
    if links.property_mask & TEXT_ROOT != 0
        && (!const { links::positions(SELECT) } || styles.is_none())
        && !plain_text_root(p)
    {
        a.count_str("layout.text-root", 1, false);
    }
    let sources = DATA.then(|| Sources::new(p));
    // Support depends on the key and links, so check it once after the census.
    let mut record = |key: &str, n| a.count_str(key, n, true);
    if (!DATA || links.data.is_none()) && needs_data(p) {
        record("resources.unlinked", 1);
    }
    let mutation_slots: BTreeSet<_> = if DATA {
        resources::inspect::<SELECT>(p, &links, host, &mut site, &mut record);
        p.mutations.iter().map(|m| m.slot).collect()
    } else {
        Default::default()
    };
    for (key, n) in catalog::section_counts(p) {
        if !theme::skips_table(links, key) {
            record(key, n);
        }
    }
    // A theme entry can change every node. Check even the rows no literal names.
    if let (false, Some(theme)) = (p.theme.is_empty(), links.theme) {
        if !theme.contextual {
            let scale = host.uikit_viewport(links.style_column);
            let contextual = |r: &exact_plan::ThemeRow| {
                let name = p.str(r.name);
                r.slices.len != 0
                    || (theme.colour)(p, name).is_none()
                        && (!p.str(r.role).is_empty()
                            || theme::family(p, name).is_none()
                                && theme::fixed_style(p, r, scale).is_none())
            };
            if !p.axes.is_empty() || p.theme.iter().any(contextual) {
                record("theme.contextual", 1);
            }
        }
    } else if !p.theme.is_empty() {
        record("theme.unlinked", 1);
    }
    let skip_seq = |k: &str| theme::contextual(links) && k.starts_with("sequences.");
    catalog::header(p, &mut |k| record(k, usize::from(!skip_seq(k))));
    catalog::features(p, &mut |pr, v| {
        if !skip_seq(pr) {
            record(&catalog::qualified(pr, v), 1);
        }
    });
    let writer = links.property_mask & CLIPBOARD_WRITER != 0;
    let mut required = None;
    let mut admits_clipboard = |site| {
        (preview || host.supports_clipboard())
            && links
                .clipboard
                .is_some_and(|check| check(p, site, writer, &mut required))
    };
    for row in &p.modules {
        if !row.live && p.str(row.package).starts_with("local/") {
            continue;
        }
        catalog::module_features(p, row, &mut |prefix, value| {
            if prefix == "modules.send" && admits_clipboard(ClipboardSite::Module(row)) {
                return;
            }
            let key = catalog::qualified(prefix, value);
            site(
                AdmissionSite::ModuleSource(p.sources[row.source.0 as usize].name),
                &key,
            );
            record(&key, 1);
        });
    }
    // A large pool can contain few live bodies. Cap temporary decompression at
    // the maximum size of the dispatch cache (16 pages). Flat pools are borrowed.
    let pool = (const { SELECT & (STYLE_MASK | STATEFUL) != 0 }
        && (!p.is_code_paged() || p.code_len() <= 256 * 1024))
        .then(|| p.code_bytes());
    let code_at = |c: Code| match &pool {
        Some(bytes) => {
            let start = c.offset as usize;
            exact_plan::CodeSlice::borrowed(&bytes[start..start + c.len as usize])
        }
        None => p.code_at(c),
    };
    // Products check even scalar bodies against the evaluator they link.
    // Charge every reference when a body is shared.
    let keep_codes = links.product.is_some() && links.body.admits.is_some();
    let mut opcodes = [0; Opcode::ALL.len()];
    let mut calls = [0; Stdlib::ALL.len()];
    let mut code_counts = KeyTable::<usize>::new();
    p.each_code(&mut |body| {
        if !keep_codes && pool.is_some() {
            let bytes = code_at(body);
            if code::Scan::scalar(&bytes).is_some() {
                opcodes[bytes[0] as usize] += 1;
                opcodes[Opcode::Return as usize] += 1;
                return;
            }
        }
        code_counts.bump_pair(body.offset, body.len);
    });
    for (offset, len, count) in code_counts.iter_pairs() {
        scan.walk(&code_at(Code { offset, len }), |i| {
            opcodes[i.op as usize] += count;
            if i.op == Opcode::Call {
                calls[i.args[0] as usize] += count;
            }
            if i.op == Opcode::Command {
                let name = p.str(StrId(i.args[0] as u32));
                let copy = i.args[1] == 1 && admits_clipboard(ClipboardSite::Command(name));
                match (name, i.args[1]) {
                    // An unreachable write needs no host command.
                    _ if copy && (!writer || controls()) => {}
                    _ if copy => record("command.copyText", count),
                    _ if controls() && name != support::ROOT_FONT_COMMAND => {}
                    #[cfg(feature = "text-export")]
                    ("saveFile", 4) if p.module_named(name).is_none() => {
                        record("command.saveFile.text", count)
                    }
                    ("openURL", 2) if one_way_url => record("command.openURL.reply", count),
                    ("setSelectionRange", 4) if commands && uikit => {
                        record("command.setSelectionRange.direction", count)
                    }
                    _ => record(&format!("command.{name}"), count),
                }
            }
            if DATA
                && i.op == Opcode::StoreSlot
                && mutation_slots.contains(&SlotsId(i.args[0] as u32))
            {
                record("mutations.assigned", count);
            }
            if i.op == Opcode::Send {
                let (true, Some(sources)) = (DATA, sources.as_ref()) else {
                    record("resources.unlinked", count);
                    return;
                };
                let name = StrId(i.args[1] as u32);
                if i.args[0] >= 1 << 24 || name.0 >= 1 << 24 {
                    record("send.operand-range", count);
                }
                let kind = sources.kind(p.str(name));
                let mutation = p.mutations.get(i.args[0] as usize);
                if matches!(kind, "sources" | "fetches") {
                    let signature = p.sources.iter().find(|s| s.name == name);
                    if signature.is_none_or(|s| {
                        u64::from(s.params.len) != i.args[2]
                            || mutation.is_none_or(|m| m.ty != s.ty)
                    }) {
                        record("send.signature", count);
                    }
                }
                let scheduled = p.failure_action(i.args[0] as usize).is_some()
                    || mutation.is_some_and(|m| {
                        m.then.is_some() || m.mode == exact_plan::MutationMode::Queue
                    });
                record("send.scheduled", if scheduled { count } else { 0 });
                if links.data.is_none_or(|d| !d.sends) {
                    record("send.unlinked", count);
                } else if kind == "sources" && links.data.is_some_and(|d| !d.calls) {
                    record("send.call-unlinked", count);
                } else if scheduled
                    && (SELECT & SCHEDULED == 0 || links.data.is_some_and(|d| !d.schedule))
                {
                    record("send.schedule-unlinked", count);
                }
                for prefix in ["send", "completion"] {
                    let key = format!("{prefix}.{kind}");
                    if matches!(kind, "modules" | "modules.live") {
                        for _ in 0..count {
                            site(AdmissionSite::Send(name), &key);
                        }
                    }
                    record(&key, count);
                }
            }
        });
    }
    for (op, n) in Opcode::ALL
        .into_iter()
        .zip(opcodes)
        .filter(|&(_, n)| n != 0)
    {
        record(&format!("opcode.{op:?}"), n);
    }
    for (f, n) in Stdlib::ALL.into_iter().zip(calls).filter(|&(_, n)| n != 0) {
        record(&format!("stdlib.{}", f.name()), n);
    }
    if (p.surface == "terminal" && links.style_column != Some(StyleColumn::Terminal))
        || !matches!(p.surface.as_str(), "" | "gui" | "terminal")
    {
        record("surface.non-gui", 1);
    }
    // Custom font stacks and members (`plan.stacks`, `plan.stack_members`, `plan.families`,
    // `plan.faces`) are carried directly to hosts by stack ordinal (`LLP 1019`).
    if let (true, Some(sources)) = (DATA, sources.as_ref()) {
        for (index, r) in p.resources.iter().enumerate() {
            let res_id = ResourcesId(index as u32);
            let kind = sources.kind(p.str(r.source));
            for prefix in ["resource", "completion"] {
                let key = format!("{prefix}.{kind}");
                if matches!(kind, "modules" | "modules.live") {
                    site(AdmissionSite::Resource(res_id), &key);
                }
                record(&key, 1);
            }
            if p.str(p.type_(r.ty).name) == "Entry" && !controls() {
                record("resources.entry", 1);
            }
        }
    }
    if SELECT & TIMERS == 0 || links.property_mask & TIMERS == 0 {
        record("timers.unlinked", p.timers.len());
    }
    for timer in &p.timers {
        let key = match (timer.frame, timer.change) {
            (true, _) => "completion.timers.frame",
            (_, true) => "completion.timers.change",
            _ => "completion.timers.interval_ms",
        };
        record(key, 1);
    }
    record("completion.module_events", p.module_events.len());
    if !theme::contextual(links) {
        let ended = p.sequences.iter().filter(|r| r.ended.is_some()).count();
        record("completion.sequences.ended", ended);
    }
    if let Some(router) = p.router {
        record("routes.unlinked", usize::from(links.routes.is_none()));
        let writes = p.writes.iter().filter(|r| r.slot == router).count();
        record("routes.navigation-effect", writes);
    }
    for r in &p.routes {
        let pattern = p.str(r.pattern);
        record("routes.pattern.root", usize::from(pattern == "/"));
        for seg in pattern.split('/').filter(|s| !s.is_empty()) {
            let key = match seg.starts_with(':') {
                true => "routes.pattern.parameter",
                false => "routes.pattern.literal",
            };
            record(key, 1);
        }
    }
    let nodes = p.nodes.len();
    let limit = exact_core::vm::VmBudget::default().mount_limit();
    record("nodes.empty-revision", usize::from(nodes == 0));
    record("nodes.boot-budget", nodes.saturating_sub(limit));
    for row in &p.derives {
        let body = code_at(row.body);
        let alias = state::direct(&body, Opcode::LoadSlot).map(SlotsId);
        if row.unsettled && row.owner.is_none() {
            scan.walk(&body, |i| {
                if matches!(
                    i.op,
                    Opcode::LoadItem | Opcode::LoadIndex | Opcode::LoadBound
                ) {
                    record("derives.computed-or-scoped", 1);
                }
            });
        } else if !row.unsettled && alias.is_some_and(|slot| p.slot(slot).ty != row.ty) {
            record("derives.alias-type", 1);
        }
    }
    let (order, _) = code::derive_order::<DATA, SELECT>(p, false).unwrap_or_else(|reason| {
        record(reason, 1);
        Default::default()
    });
    if SELECT & COMPONENTS == 0 || links.property_mask & COMPONENTS == 0 {
        record("components.unlinked", p.component_defs.len());
    }
    let parent = p.layout_parents();
    if !p.regions.is_empty() || !p.component_uses.is_empty() {
        if links.regions.is_some_and(|r| r.kept.is_none())
            && p.regions
                .iter()
                .zip(p.component_regions())
                .any(|(r, skip)| !skip && r.kind == exact_plan::RegionKind::Each)
        {
            record("regions.kept-unlinked", 1);
        }
        let columns = links.selected_columns::<SELECT>();
        let region_styles = styles.copied().map(|mut s| {
            s.baked = s.baked.filter(|_| SELECT & MOUNTED_STYLE != 0);
            (host, s)
        });
        if let Err(r) = links
            .region_shape::<SELECT>(p)
            .ok_or("regions.unlinked")
            .and_then(|f| f(p, region_styles.as_ref(), columns))
        {
            record(r, 1);
        }
    }
    let rule_key = |kind: BindingKind, id: u16| (u128::from(kind as u8) << 16) | u128::from(id);
    let mut rules = KeyTable::<(String, Option<Lower>, usize, [u16; 4])>::new();
    use selected::{BindingPage, CheckedBinding};
    // Candidate indices can outlive a page. Only a full match in the current
    // page permits reuse, including the property and any deferred refusal.
    let (count, slot) = p.bindings.fact_slots();
    let shared_slots = count < p.bindings.len();
    let mut pages = Vec::<BindingPage>::with_capacity(count.div_ceil(PAGE));
    let mut repeated = (SELECT & BOUND_STYLE != 0 && p.bindings.cacheable_len() != 0)
        .then(|| exact_plan::BindingCache::new(count));
    let mut next = 0;
    let mut implied_count = 0;
    let mut refused_layout = 0;
    let mut duplicate_layout = false;
    // First occurrences append their refusals in increasing slot order.
    let mut slot_events = Vec::<(usize, String)>::new();
    let mut refused_axes = BTreeMap::new();
    let placed_grid = core::cell::LazyCell::new(|| {
        p.bindings.iter().any(|b| {
            b.kind == BindingKind::Style
                && (b.id == StyleId::GridColumn as u16 || b.id == StyleId::GridRow as u16)
        })
    });
    let bound_styles = styles.filter(|_| SELECT & BOUND_STYLE != 0);
    let block_guard = bound_styles.and_then(|u| u.block);
    let (mut has_block, mut has_computed) = (false, false);
    let (mut missing_typography, mut missing_stacking) = (false, false);
    let named = styles.and_then(|s| s.named);
    let display_scope = styles.and_then(|unit| unit.display_scope);
    let mut scope = DisplayScope {
        plan: p,
        order: &order,
        inputs: None,
    };
    let grid_guard = styles.and_then(|unit| unit.grid?.guard_in_scope);
    #[cfg(not(exact_core_no_std))]
    let rotations = styles.and_then(|unit| unit.paint?.rotation);
    let binding_gap = |paint: bool, closed: bool| {
        if SELECT & BOUND_STYLE == 0 || links.product.is_none() {
            "style-binding.computed"
        } else if paint && styles.and_then(|s| s.paint?.bind).is_none() {
            "paint.binding-unlinked"
        } else if !paint && styles.and_then(|s| s.bind).is_none() {
            "style.binding-unlinked"
        } else if closed {
            "style.value-unlinked"
        } else {
            "style-binding.computed"
        }
    };
    #[cfg(exact_native)]
    let mut native_required = 0;
    for (index, b) in p.bindings.iter().enumerate() {
        let id = BindingsId(index as u32);
        let switch_size = SELECT & LISTS != 0 && implicit_control_size(&b);
        if b.kind == BindingKind::Style && !b.written {
            site(AdmissionSite::Binding(id), "style-binding.implied");
            implied_count += usize::from(!switch_size);
        }
        let mut s = slot(id);
        if let Some(cache) = &mut repeated {
            // A flat table needs a wire index for each occurrence. Its cached
            // positions and refusal sites live only as long as the current page.
            if index != 0 && index % PAGE == 0 {
                cache.clear();
                slot_events.clear();
            }
            s = cache.get_or_insert_with(b, || index);
        }
        if s < next {
            let page = &mut pages[s / PAGE];
            if repeated.is_some() {
                page.indices.push(page.indices[s % PAGE]);
                next += 1;
            }
            let c = &page.rows[page.indices[s % PAGE] as usize];
            rules.by_index_mut(c.rule_idx).2 += 1;
            let start = slot_events.partition_point(|(slot, _)| *slot < s);
            let events = &slot_events[start..];
            for (_, key) in events.iter().take_while(|(slot, _)| *slot == s) {
                site(AdmissionSite::Binding(id), key);
                a.count_str(key, 1, true);
            }
            if c.refused_layout {
                site(AdmissionSite::Binding(id), "style-binding.computed");
                refused_layout += 1;
            }
            if let Some(gap) = c.refused_axis {
                refused_axes.insert(id, gap);
            }
            continue;
        }
        let mut emit = |key: &str| {
            site(AdmissionSite::Binding(id), key);
            a.count_str(key, 1, true);
            if shared_slots || repeated.is_some() {
                slot_events.push((s, key.into()));
            }
        };
        missing_typography |= !missing_typography
            && styles.and_then(|u| u.typography).is_none()
            && style_selection::typography_style(&b);
        missing_stacking |= !missing_stacking
            && SELECT & links.property_mask & PAINT_ORDER == 0
            && style_selection::stacking_style(&b);
        #[cfg(exact_native)]
        {
            native_required |= native_tables::binding(&b);
        }
        // Grouped switches share the button size ordinal. Count their rule
        // only as implied metadata, separate from any button on the same page.
        let key = rule_key(b.kind, b.id) | (u128::from(switch_size) << 24);
        let (rule_idx, _) = rules.get_or_insert_with(key, || {
            let key = if switch_size {
                "style-binding.implied".into()
            } else {
                binding_name(&b)
            };
            let rule =
                lookup(&key).or_else(|| columns::column(&b, links.selected_columns::<SELECT>()));
            (key, rule, 0, [0u16; 4])
        });
        rules.by_index_mut(rule_idx).2 += 1;
        let (key, rule, _, _) = rules.by_index(rule_idx);
        let rule = *rule;
        if styled
            && b.is_style(StyleId::SafeArea)
            && code::binding_values::<SELECT>(p, &b, None, true, false, |value| {
                exact_schema::safe_area::Ignore::from_plan(value.as_str()?).map(|_| ())
            })
            .is_none()
        {
            emit("value.style.safe_area");
        }
        #[cfg(not(exact_core_no_std))]
        // Android checks the angle on the node because only a painted leaf can move.
        if rule.is_some()
            && presentation::rotates(&b)
            && rotations.is_none_or(|check| host != AndroidCanvas && !(check.binding)(p, &b, host))
        {
            emit(&format!("value.{key}"));
        }
        #[cfg(not(exact_core_no_std))]
        if apple
            && matches!(key.as_str(), "style.transition" | "style.layout_transition")
            && styles.is_none_or(|s| !presentation::transition_supported(p, &b, host, s.parse))
        {
            emit(&format!("value.{key}"));
        }
        let style = rule.and_then(Lower::style);
        // A style row nothing lowers asks no style link of its product.
        let lowered = b.kind == BindingKind::Style && !matches!(rule, Some(Lower::Metadata));
        let filter = matches!(rule, Some(Lower::Paint(id)) if id == StyleId::Filter as u16);
        let controls_need_style =
            controls() && (filter || matches!(style, Some(P::GRID_COLUMNS | P::DISPLAY)));
        let unlinked = if !styled && (lowered || style.is_some()) {
            Some("style.unlinked")
        } else if SELECT & BORDERS == 0 && style.is_some_and(|p| p.border_style_side().is_some()) {
            Some("style.border-unlinked")
        } else if !words && word_binding(&b, cfg!(exact_native)) {
            Some("property-words.unlinked")
        } else {
            None
        };
        let mut c = CheckedBinding {
            rule_idx,
            written: b.written,
            ..Default::default()
        };
        let mut closed = false;
        if let Some(reason) = unlinked {
            if bound_overflow(p, &b) {
                c.refused_axis = Some("style.unlinked");
                refused_axes.insert(id, "style.unlinked");
            } else {
                emit(reason);
            }
            if controls_need_style && scan.literal(&code_at(b.expr)).is_err() {
                site(AdmissionSite::Binding(id), "style-binding.computed");
                refused_layout += 1;
                c.refused_layout = true;
            }
        } else if words && host != UIKit && key == "style.press_haptic" {
            c.check_press_target = code::selected_press_cue::<SELECT>(p, &b, links.property_mask);
        } else if let Some(rule) = rule {
            match scan.literal(&code_at(b.expr)) {
                Ok(value) => {
                    // Admission needs only the presence of text. Mount reads its string from the plan.
                    c.literal = match translate::binding::<SELECT>(p, &b, rule, value, links) {
                        Some(translate::Binding::Text(_)) => Some(translate::Binding::NoLayout),
                        literal => literal,
                    };
                    let word = match value {
                        code::Value::Str(id) => Some(p.str(id)),
                        _ => None,
                    };
                    use {translate::Binding::Linked, StyleValue::LengthRamp};
                    let missing_name = match c.literal {
                        Some(Linked(_, LengthRamp(id))) => named.is_none_or(|s| !s.has_length(id)),
                        Some(Linked(_, v)) => named.is_none() && v.named_font().is_some(),
                        // A named font size or its alias starts with '-'.
                        None if named.is_none() && matches!(rule, Lower::Style(P::FONT_SIZE)) => {
                            word.is_some_and(|s| s.trim_start().starts_with('-'))
                        }
                        _ => false,
                    };
                    if matches!(rule, Lower::Style(P::COLOR | P::FONT_FAMILY))
                        && links.theme.is_none()
                        && word.is_some_and(|s| theme::entry(p, s).is_some())
                    {
                        // The token takes its colour or family from the missing theme.
                    } else if missing_name {
                        emit("style.named-unlinked");
                    } else if styled
                        && links.product.is_some()
                        && !b.written
                        && c.literal.is_none()
                        && matches!(rule, Lower::Style(_))
                        && word.is_some_and(|name| name.starts_with("-exact-"))
                    {
                        emit("style.metric-unlinked");
                    } else if matches!(rule, Lower::Style(_))
                        && !matches!(c.literal, Some(translate::Binding::Style(..)))
                        && !matches!(c.literal, Some(translate::Binding::Clear(_))
                            if styled && baked::scalar_clear(p, word))
                        && (SELECT & MOUNTED_STYLE == 0
                            || (c.literal.is_some() || links.product.is_some())
                                && styles.and_then(|s| s.baked).is_none())
                    {
                        emit("style-literal.unlinked");
                    } else if (matches!(rule, Lower::Paint(_))
                        && !matches!(c.literal, Some(translate::Binding::NoLayout))
                        || matches!(rule, Lower::PlaceholderColour))
                        && (SELECT & MOUNTED_STYLE == 0 || styles.and_then(|s| s.paint).is_none())
                    {
                        emit("paint.unlinked");
                    } else if c.literal.is_none() {
                        if theme::contextual(links)
                            && matches!(rule, Lower::Paint(_))
                            && word.is_some_and(|s| s.trim_start().starts_with("color("))
                        {
                            // Deferred to scene projection when mounted.
                        } else if styled && links.product.is_some() && b.kind == BindingKind::Style
                        {
                            emit("style.value-unlinked");
                        } else {
                            emit(&format!("value.{key}"));
                        }
                    }
                }
                Err(code::ExpressionError::Shape) => emit("expression.literal-shape"),
                Err(code::ExpressionError::Opcode(op)) => {
                    if words
                        && matches!(
                            rule,
                            Lower::Property(
                                support::Field::Role
                                    | support::Field::String(
                                        exact_core::scene_delta::StringProperty::NavigationBar
                                    )
                            )
                        )
                    {
                        let initial = state::direct(&code_at(b.expr), Opcode::LoadSlot)
                            .and_then(|id| scan.literal(&code_at(p.slot(SlotsId(id)).init)).ok());
                        if let Some(code::Value::Str(word)) = initial {
                            if !translate::first_word(rule, p.str(word)) {
                                emit(&format!("value.{key}"));
                            }
                        }
                    }
                    let paint = matches!(rule, Lower::Paint(_) | Lower::PlaceholderColour);
                    let edge_missing = SELECT & BOUND_STYLE != 0
                        && links.product.is_some_and(|product| {
                            style.is_some_and(|p| {
                                p.border_width_side().is_some() || p.border_style_side().is_some()
                            }) && !product.bound_edges.contains(&b.id)
                        });
                    // The entry's own selection reads the guard, whatever binder its links name.
                    let unchecked_environment = style.zip(styles).filter(|(prop, unit)| {
                        unit.insets.is_none()
                            || (prop.font_math() && unit.font_math.is_none())
                            || (*prop == P::LINE_HEIGHT && unit.named.is_none())
                    });
                    let mut environment_gap = None;
                    // Explicit lines and spans can leave holes in an automatic row.
                    let grid_missing = SELECT & BOUND_STYLE != 0
                        && style == Some(P::GRID_COLUMNS)
                        && (grid_guard.is_none()
                            || *placed_grid
                            || styles
                                .and_then(|unit| (unit.grid?.columns)(p, &b))
                                .is_none());
                    let (mut block, mut none, mut other_display) = (false, false, false);
                    closed = SELECT & BOUND_STYLE != 0
                        && code::guarded_values::<SELECT>(p, &b, |v| {
                            if style == Some(P::DISPLAY) {
                                let word = v.as_str()?;
                                match word {
                                    "block" => block = true,
                                    "none" => none = true,
                                    _ => other_display = true,
                                }
                                for token in p.theme.iter().filter(|t| p.str(t.name) == word) {
                                    // The style parser expands lengths before decoding the keyword.
                                    if token.kind == 1 {
                                        return None;
                                    }
                                    c.themed_display = true;
                                }
                            }
                            if let Some((prop, unit)) = unchecked_environment {
                                if let Some(Declaration::Set(value)) = (unit.parse)(p, &b, &v) {
                                    environment_gap =
                                        environment_gap.or(unit.missing_environment(prop, value));
                                }
                            }
                            Some(())
                        })
                        .is_some();
                    if let Some(gap) = environment_gap.filter(|_| closed) {
                        emit(gap);
                    }
                    // A dynamic binder can know calls that the entry does not link.
                    let filter_guard = SELECT & GUARD_CALLS != 0
                        && filter
                        && closed
                        && code::closed_values(p, &b, |_| Some(())).is_none();
                    c.node_check = filter_guard;
                    let masked = SELECT & GUARD_CALLS != 0
                        && links.property_mask & GUARD_CALLS == 0
                        && (filter_guard
                            || style == Some(P::DISPLAY) && computed::needs_guard_calls(p, &b));
                    let dynamic = links.product.is_none() && SELECT & GUARD_CALLS != 0;
                    let paint_ready =
                        paint && (!filter || SELECT & MOUNTED_STYLE != 0 && (closed || dynamic));
                    c.computed = !masked
                        && !edge_missing
                        && (!block || (!other_display && block_guard.is_some()))
                        && !grid_missing
                        && SELECT & BOUND_STYLE != 0
                        && (style.is_some_and(|prop| {
                            closed || crate::computed::open_style_supported(prop)
                        }) || paint_ready)
                        && styles.and_then(|unit| unit.prepare(p, &b, paint)).is_some();
                    has_computed |= c.computed;
                    if c.computed && block {
                        has_block = true;
                        c.block_choice = Some(none);
                    }
                    let dynamic_field_type = matches!(rule, Lower::ControlType)
                        && words
                        && links.selected_columns::<SELECT>().is_some()
                        && theme::dynamic_text_input_type(p, &b);
                    if const { links::positions(SELECT) } && style == Some(P::POSITION) && !closed {
                        // Defer this finding until the box pass can name its node.
                    } else if !c.computed && style == Some(P::OVERFLOW_X) {
                        let gap = binding_gap(false, closed);
                        c.refused_axis = Some(gap);
                        refused_axes.insert(id, gap);
                    } else if !c.computed && (masked || controls_need_style) {
                        site(AdmissionSite::Binding(id), "style-binding.computed");
                        refused_layout += 1;
                        c.refused_layout = true;
                    } else if !c.computed
                        && !dynamic_field_type
                        && !matches!(rule, Lower::Property(_) | Lower::Column(..))
                        && !(matches!(rule, Lower::Metadata)
                            && b.kind == BindingKind::Style
                            && (b.id == exact_schema::StyleId::RotateAxis as u16
                                || theme::contextual(links)
                                || (SELECT & COMPONENTS != 0 && !p.component_defs.is_empty())))
                        && !(matches!(rule, Lower::ControlType) && theme::contextual(links))
                        && exact_core_eval::supported_opcode(op)
                    {
                        if matches!(rule, Lower::ControlType) {
                            emit(&format!("value.{key}"));
                        } else {
                            emit(if edge_missing {
                                "style.border-binding-unlinked"
                            } else if paint || style.is_some() {
                                binding_gap(paint, closed)
                            } else {
                                "style-binding.computed"
                            });
                        }
                    }
                }
            }
        }
        if let Some(translate::Binding::Paint(paint::PaintField::Border(side), is_current)) =
            c.literal
        {
            c.border = 1 << (side + if is_current { 4 } else { 0 });
        } else if SELECT & BOUND_STYLE != 0 && c.computed && b.kind == BindingKind::Style {
            if let Some((unit, paint::PaintField::Border(side))) = styles.zip(
                vocab::StyleId::from_bit(u32::from(b.id)).and_then(|sid| paint::field(sid.name())),
            ) {
                // An open binding has already passed the selected paint reader.
                let explicit = !closed
                    || code::guarded_values::<SELECT>(p, &b, |v| {
                        matches!(
                            (unit.parse)(p, &b, &v),
                            Some(Declaration::Paint(op))
                                if !matches!(op.value, paint::PaintValue::Current)
                        )
                        .then_some(())
                    })
                    .is_some();
                c.border = u8::from(explicit) << side;
            }
        }
        c.percent_block_offset = SELECT & BOUND_STYLE != 0
            && c.computed
            && style_selection::percent_block_offset::<SELECT>(p, &b, styles);
        c.reverse_scroll =
            styled && b.is_style(StyleId::FlexDirection) && sites::reverses_scroll(p, &b);
        c.node_check |= c.reverse_scroll
            || c.check_press_target
            || c.refused_axis.is_some()
            || selected::needs_node_check::<SELECT>(&b, rule, c.computed);
        next += 1;
        if s % PAGE == 0 {
            pages.push(BindingPage {
                indices: Vec::with_capacity(PAGE.min(count - s)),
                rows: Vec::new(),
            });
        }
        let BindingPage { indices, rows } = pages.last_mut().unwrap();
        let recent = &mut rules.by_index_mut(rule_idx).3;
        if let Some(&slot_idx) = recent.iter().find(|&&i| rows.get(i as usize) == Some(&c)) {
            indices.push(slot_idx);
        } else {
            recent.rotate_right(1);
            recent[0] = rows.len() as u16;
            indices.push(recent[0]);
            rows.push(c);
        }
    }
    drop(slot_events);
    let binding = |id| {
        let s = slot(id);
        let page = &pages[s / PAGE];
        &page.rows[page.indices[s % PAGE] as usize]
    };
    a.count_str("style-binding.implied", implied_count, true);
    for (key, _, n, _) in rules.values() {
        a.count_str(key, *n, true);
    }
    a.count_str(
        "layout.typography-unlinked",
        usize::from(missing_typography),
        true,
    );
    #[cfg(exact_native)]
    {
        let sel = StyleId::UserSelect as u16;
        let linked = support::unread_style::<SELECT>(sel)
            && rules
                .get(rule_key(BindingKind::Style, sel))
                .is_some_and(|r| r.1.is_some());
        native_required |= native_tables::handlers(p, linked);
        let gap = (native_required & !native_tables).count_ones() as usize;
        a.count_str("prop.native-tables-unlinked", gap, true);
    }
    use exact_core::layout_seam::eligibility::{
        caption_gaps, tree_gaps, BindingUse, BoxKind, BoxStyle,
    };
    use exact_core::layout_seam::LayoutRefusalKey::*;
    if links.layout.is_none() && needs_layout(p) {
        a.count_str("layout.container-unlinked", 1, true);
    }
    if styled {
        if let Some(product) = links.product.filter(|g| !g.flex || !g.grid) {
            let (flex, grid) = if SELECT & links.property_mask & LISTS != 0 {
                computed::solvers::<SELECT>(p)
            } else {
                computed::declared_solvers::<SELECT>(p)
            };
            let flex = flex || (!product.flex && links.sheet_headers(p).is_some());
            a.count_str(UnlinkedFlex.key(), usize::from(flex && !product.flex), true);
            a.count_str(UnlinkedGrid.key(), usize::from(grid && !product.grid), true);
        }
    }
    let mut boxes = Vec::with_capacity(p.nodes.len());
    let mut children = vec![0usize; p.nodes.len()];
    let has_prop = |id: PropId| rules.contains_key(rule_key(BindingKind::Prop, id as u16));
    let has_style = |id: StyleId| rules.contains_key(rule_key(BindingKind::Style, id as u16));
    let has_list_props = has_prop(PropId::Virtualized)
        || has_prop(PropId::InitialItemCount)
        || has_prop(PropId::ReachMargin);
    for n in p.nodes.iter() {
        if let Some(parent) = n.parent {
            children[parent.0 as usize] += 1;
        }
    }
    let mount_parents =
        core::cell::LazyCell::new(|| crate::sites::mount_parents(p).collect::<BTreeSet<_>>());
    let fixed_children =
        |i: usize, count| children[i] == count && !mount_parents.contains(&NodesId(i as u32));
    let is_leaf = |i| fixed_children(i, 0);
    let control_ancestors = (SELECT & BOUND_STYLE != 0
        && has_computed
        && (has_style(StyleId::Direction) || has_style(StyleId::Appearance)))
    .then(|| computed::control_ancestors(p))
    .unwrap_or_default();
    let mut region_span = None;
    let mut in_region = |n| {
        let span = region_span.get_or_insert_with(|| links.regions.and_then(|r| (r.interval)(p)));
        regions::in_forest(p, *span, n)
    };
    let mut horizontal_ports = None;
    let mut glyph_sites = None;
    let mut offsets = bound_styles.and_then(|s| Some((s.offsets?, s.parse, Default::default())));
    // When the style checks own the index, text-only products retain its destructor.
    let index = (SELECT & COMPONENTS != 0).then(Default::default);
    let mounts = Mounts::<SELECT> {
        plan: p,
        components: index.as_ref(),
    };
    let mut opt_outs = StyleOptOuts::new(mounts, if uikit { UIKit } else { host });
    opt_outs.preview = preview;
    let filters = host == UIKit && has_style(StyleId::Filter);
    let has_semantic_tag = words && has_prop(PropId::SemanticTag);
    let has_refreshing = has_prop(PropId::Refreshing);
    let has_submit = lookup("handlers.event.submit").is_some();
    let has_error = lookup("handlers.event.error").is_some();
    #[cfg(feature = "desktop-audio")]
    let audio = host == AdmissionHost::Portable && links.native.is_some_and(|t| t.desktop_audio);
    #[cfg(feature = "desktop-audio")]
    let timed = audio && links.native.is_some_and(|t| t.media_time);
    let has_drag_start = lookup("handlers.event.scrolldragstart").is_some();
    let has_refresh = lookup("handlers.event.refresh").is_some();
    #[cfg(not(exact_core_no_std))]
    let android_motion = styled
        && host == AndroidCanvas
        && (has_style(StyleId::Rotate)
            || has_style(StyleId::RotateAxis)
            || has_style(StyleId::LayoutTransition));
    let mut node_counts = [0usize; 256];
    let mut node_info: [Option<(Option<&'static str>, bool)>; 256] = [None; 256];
    let (mut arm_nodes, mut surface_nodes) = (0usize, 0usize);
    let cache_boxes = styled && p.nodes.len() >= 128;
    let mut box_cache = selected::BoxCache::new();
    let mut sig = Vec::new();
    let mut choices = const { links::positions(SELECT) }.then(Vec::new);
    let mut guard_checked = KeyTable::<bool>::new();
    for (i, n) in p.nodes.iter().enumerate() {
        let node_id = NodesId(i as u32);
        if SELECT & links.property_mask & LISTS != 0
            && (n.node_type == vocab::NodeType::List as u8
                || !n.handlers.is_empty()
                || has_list_props)
        {
            let mut record = |key: String, row| {
                site(row, &key);
                a.count_str(&key, 1, true);
            };
            lists::inspect::<SELECT>(p, node_id, links, target, &fixed_children, &mut record);
        }
        let opt_out = opt_outs.for_node(n);
        if filters {
            let linked = |id, b: &_| {
                rules
                    .by_index(binding(id).rule_idx)
                    .1
                    .and_then(|_| opt_out(b))
            };
            for id in n.bindings.iter().filter(|id| {
                let b = p.binding(*id);
                b.is_style(StyleId::Filter)
            }) {
                if !is_leaf(i)
                    || (n.node_type != NodeType::Image as u8
                        && !sites::foreground_text(p, node_id, &linked))
                {
                    site(AdmissionSite::Binding(id), "value.style.filter");
                    a.count_str("value.style.filter", 1, true);
                }
            }
        }
        if SELECT & BOUND_STYLE != 0
            && control_ancestors.get(i) == Some(&true)
            && n.bindings.iter().any(|id| {
                let b = binding(id);
                b.computed
                    && match rules.by_index(b.rule_idx).1.and_then(Lower::style) {
                        Some(P::DIRECTION) => true,
                        Some(P::APPEARANCE) => matches!(
                            NodeType::from_wire(n.node_type),
                            Some(NodeType::Control | NodeType::Pressable | NodeType::TextInput)
                        ),
                        _ => false,
                    }
            })
        {
            a.count_str("style-binding.control-inheritance", 1, true);
        }
        #[cfg(exact_native)]
        if has_semantic_tag
            && p.router.is_some()
            && n.parent.is_some_and(|id| {
                node_bindings(p, &p.node(id)).any(|b| b.is_prop(PropId::NavigationKey))
            })
            && node_bindings(p, &n).any(|b| {
                b.is_prop(PropId::SemanticTag)
                    && direct(&code_at(b.expr), Opcode::Str).is_none()
                    && code::closed_values(p, &b, |v| (v.as_str()? != "header").then_some(()))
                        .is_none()
            })
        {
            a.count_str("layout.covered-header", 1, true);
        }
        let regional_description = has_semantic_tag
            && tags::inspect(
                p,
                &n,
                links.regions.and_then(|r| r.descriptions),
                &mut in_region,
                &mut |key, count| a.count(key, count, true),
            );
        let (name, text) = *node_info[n.node_type as usize].get_or_insert_with(|| {
            let key = ordinal("node", catalog::NODES, n.node_type.into());
            let is_text = matches!(lookup(&key), Some(Lower::Node(k)) if k.is_text());
            (catalog::name(catalog::NODES, n.node_type.into()), is_text)
        });
        node_counts[n.node_type as usize] += 1;
        arm_nodes += usize::from(n.arm.is_some());
        surface_nodes += usize::from(n.surface.is_some());
        #[cfg(feature = "desktop-audio")]
        let listening = audio
            && name == Some("Video")
            && links
                .native
                .is_some_and(|t| native_tables::desktop_media(p, &n, t));
        #[cfg(not(feature = "desktop-audio"))]
        let listening = false;
        if name == Some("Video") && !listening {
            let sound = native_tables::is_audio(p, &n);
            #[cfg(feature = "desktop-audio")]
            if audio && !sound {
                a.count_str("node.UnsupportedVideo", 1, true);
            }
            if sound && (host != UIKit || !native_tables::foreground_audio(p, &n)) {
                a.count_str("node.Audio", 1, true);
            }
            if !preview && !matches!(host, UIKit | AppKit | AndroidCanvas) {
                for id in n.bindings.iter() {
                    if native_tables::requests_playback_controls(p, &p.binding(id)) {
                        a.count_str("value.prop.controls", 1, true);
                    }
                }
            }
        }
        #[cfg(exact_native)]
        if words && name == Some("TextInput") {
            let bad = n.bindings.iter().filter(|&id| {
                binding(id).literal.is_some()
                    && native_tables::unsupported_field_type(p, &p.binding(id)).is_some()
            });
            a.count_str("value.prop.type", bad.count(), true);
        }
        if clips.is_none() && sites::needs_clips(p, &n) {
            a.count_str("layout.clips-unlinked", 1, true);
        }
        // The scene clips a node on both axes or neither.
        if name == Some("ScrollView") || SELECT & LISTS != 0 && name == Some("List") {
            let [x, y] = sites::axes(clips, p, &n);
            if x != y {
                a.count_str("layout.overflow-axis", 1, true);
            }
        }
        // The core sizes native buttons, progress indicators, and form control marks from
        // schema metrics (`LLP 1069.001`).
        let (button, button_box) = match name {
            Some("Control") => {
                let button = sites::button(p, &n);
                if !button
                    && sites::progress(p, &n).is_none()
                    && sites::form_control(p, &n).is_none()
                    && !controls()
                {
                    a.count_str("layout.control-metrics", 1, true);
                }
                (button, false)
            }
            Some("Pressable") => (false, sites::button_box(p, &n)),
            _ => (false, false),
        };
        for h in n.handlers.iter().map(|id| p.handler(id)) {
            if let Some(key) = match h.event {
                E::Drop if !node_bindings(p, &n).any(|b| b.is_prop(PropId::DropAccept)) => {
                    Some("handlers.drop-target")
                }
                E::Selectionchange if uikit && !native_tables::is_textarea(p, &n) => {
                    Some("handlers.selectionchange-target")
                }
                E::Submit
                    if has_submit
                        && name != Some("NativeView")
                        && (name != Some("TextInput")
                            || node_bindings(p, &n).any(|b| {
                                b.is_prop(PropId::SemanticTag)
                                    && direct(&code_at(b.expr), Opcode::Str)
                                        .is_none_or(|id| p.str(exact_plan::StrId(id)) == "textarea")
                            })) =>
                {
                    Some("handlers.submit-target")
                }
                #[cfg(feature = "desktop-audio")]
                E::Ended if audio && !listening => Some("handlers.ended-target"),
                #[cfg(feature = "desktop-audio")]
                E::Timeupdate | E::Durationchange if timed && !listening => {
                    Some("handlers.media-time-target")
                }
                #[cfg(feature = "desktop-audio")]
                E::Error if audio && !listening && links.property_mask & IMAGE_ERRORS == 0 => {
                    Some("handlers.error-target")
                }
                E::Error if has_error && name != Some("Image") && !listening => {
                    Some("handlers.error-target")
                }
                E::Scrolldragstart if has_drag_start && !is_refresh_owner(n.node_type) => {
                    Some("handlers.scrolldragstart-target")
                }
                E::Refresh if has_refresh && !is_refresh_owner(n.node_type) => {
                    Some("handlers.refresh-target")
                }
                _ => None,
            } {
                a.count_str(key, 1, true);
            }
        }
        if has_refreshing && !is_refresh_owner(n.node_type) && node_binds_refreshing(p, &n) {
            a.count_str("prop.refreshing-target", 1, true);
        }
        let kind = BoxKind {
            text,
            button,
            button_box,
            control: name == Some("Control"),
            field: name == Some("TextInput"),
            image: name == Some("Image"),
            metadata: name == Some("Head"),
        };
        if kind.button_box && links.product.is_some_and(|g| !g.buttons) {
            a.count_str("layout.button-frame-unlinked", 1, true);
        }
        let layout_parent = parent(&n);
        let direct_child =
            !kind.image || layout_parent.is_none_or(|id| parent(&p.node(id)).is_none());
        let (mut fixed_border, mut any_node_check, mut has_percent) = (0u8, false, false);
        let (mut display_count, mut grid_count) = (0u8, 0u8);
        sig.clear();
        for id in n.bindings.iter() {
            let s = slot(id);
            let (page, row) = (s / PAGE, pages[s / PAGE].indices[s % PAGE]);
            let checked = &pages[page].rows[row as usize];
            fixed_border = (fixed_border & !(checked.border >> 4)) | (checked.border & 0x0f);
            any_node_check |= checked.node_check;
            has_percent |= checked.percent_block_offset;
            if cache_boxes {
                sig.push((page * PAGE + usize::from(row)) as u32);
            }
            let style = rules.by_index(checked.rule_idx).1.and_then(Lower::style);
            if const { links::positions(SELECT) }
                && style == Some(P::POSITION)
                && checked.literal.is_none()
            {
                if let Some(known) =
                    style_selection::Positions::of::<SELECT>(p, &p.binding(id), styles)
                {
                    let choices = choices.as_mut().unwrap();
                    choices.resize(i + 1, None);
                    choices[i] = Some(known);
                } else {
                    site(
                        AdmissionSite::NodeBinding(node_id, id),
                        "style-binding.computed",
                    );
                    refused_layout += 1;
                }
            }
            display_count = display_count.saturating_add(u8::from(style == Some(P::DISPLAY)));
            grid_count = grid_count.saturating_add(u8::from(style == Some(P::GRID_COLUMNS)));
        }
        // A percentage offset needs the basis proved for this node's own parent.
        let summary = box_cache.inspect_or_cached(
            cache_boxes && !has_percent,
            kind,
            direct_child,
            &sig,
            |key| {
                duplicate_layout |=
                    regional_description && key == "style-binding.duplicate-computed";
                a.count_str(key, 1, true);
            },
            |kind, on_gap| {
                let mut offset_basis = None;
                let declarations = n.bindings.iter().map(|id| {
                    let checked = binding(id);
                    let (name, rule, _, _) = rules.by_index(checked.rule_idx);
                    let value = match checked.literal {
                        Some(translate::Binding::Style(_, v))
                        | Some(translate::Binding::Linked(_, v)) => Some(v),
                        _ => None,
                    };
                    BindingUse {
                        name,
                        computed: matches!(
                            rule,
                            Some(Lower::Style(_) | Lower::Paint(_) | Lower::PlaceholderColour)
                        )
                        .then_some(checked.literal.is_none()),
                        computed_block_offset: checked.percent_block_offset
                            && !offsets.as_mut().is_some_and(|(proof, parse, bases)| {
                                *offset_basis.get_or_insert_with(|| {
                                    let terminal =
                                        links.style_column == Some(StyleColumn::Terminal);
                                    (proof.covers)(bases, p, &n, *parse, terminal)
                                })
                            }),
                        style: rule.and_then(Lower::style).map(|p| (p, value)),
                        text: matches!(rule, Some(Lower::Property(support::Field::Text))),
                        written: checked.written,
                    }
                });
                let mut box_style = BoxStyle::inspect(kind, direct_child, declarations, on_gap);
                box_style.fixed_border_colours = fixed_border;
                box_style.summary(SELECT & VIEWPORT_MINIMA != 0)
            },
        );
        boxes.push(summary);
        if !any_node_check {
            continue;
        }
        #[cfg(not(exact_core_no_std))]
        let mut rotation = None;
        #[cfg(not(exact_core_no_std))]
        let painted_leaf = android_motion
            && is_leaf(i)
            && matches!(name, Some("Text" | "Image" | "View" | "Pressable"));
        for id in n.bindings.iter() {
            let checked = binding(id);
            if !checked.node_check {
                continue;
            }
            let b = p.binding(id);
            let (bname, rule, _, _) = rules.by_index(checked.rule_idx);
            let location = AdmissionSite::NodeBinding(node_id, id);
            let mut mark = |at, key: &str, count: bool| {
                site(at, key);
                a.count_str(key, usize::from(count), true);
            };
            if b.is_style(StyleId::ControlSize)
                && rule.is_some()
                && !sites::control_sizing::<SELECT>(p, &n, &b)
            {
                mark(location, "value.style.control_size", true);
            }
            if b.is_style(StyleId::ClipRule) {
                let svg = n.node_type == vocab::NodeType::Svg as u8 || sites::svg_part(&n);
                let valid = literal_value(p, &b)
                    .is_some_and(|v| matches!(v.as_str(), Some("nonzero" | "evenodd")));
                if !svg || !valid {
                    mark(location, "value.style.clip_rule", true);
                }
            }
            #[cfg(any(not(exact_core_product), exact_vectors))]
            if b.is_style(StyleId::Transform) && (checked.literal.is_none() || !sites::svg_part(&n))
            {
                mark(location, "value.style.transform", true);
            }
            if (b.is_style(StyleId::FieldSizing) || b.is_style(StyleId::Resize))
                && rule.is_some()
                && !sites::editor_sizing(p, &n, &b)
            {
                mark(location, &format!("value.{bname}"), true);
            }
            if checked.check_press_target
                && (name != Some("Text") || crate::has_press_action(p, &n))
            {
                mark(location, "value.style.press_haptic", true);
            }
            if checked.reverse_scroll && matches!(name, Some("ScrollView" | "List")) {
                mark(location, ReverseScroll.key(), true);
            }
            if name != Some("View") && b.is_style(StyleId::BackgroundImage) {
                mark(location, "value.style.background_image", true);
            }
            #[cfg(not(exact_core_no_std))]
            if android_motion {
                if let Some(key) = presentation::android_motion_refusal(p, &b, painted_leaf) {
                    mark(AdmissionSite::Binding(id), key, true);
                }
            }
            #[cfg(not(exact_core_no_std))]
            if let Some(check) =
                rotations.filter(|_| (uikit || preview) && b.is_prop(PropId::TransformDragFor))
            {
                if let Some((at, key)) = match check.photo {
                    Some(photo) => photo(p, node_id)
                        .map(|(n, b)| (AdmissionSite::NodeBinding(n, b), "value.style.rotate")),
                    None => Some((location, "style.value-unlinked")),
                } {
                    mark(at, key, true);
                }
            }
            #[cfg(not(exact_core_no_std))]
            if rule.is_some()
                && presentation::rotates(&b)
                && rotations.zip(styles).is_some_and(|(check, unit)| {
                    !*rotation.get_or_insert_with(|| {
                        let calls = SELECT & links.property_mask & GUARD_CALLS != 0;
                        (check.node)(p, &n, host, unit.parse, calls)
                    })
                })
            {
                mark(location, &format!("value.{bname}"), true);
            }
            #[cfg(not(exact_core_no_std))]
            if b.is_style(StyleId::TransformOrigin)
                && (!apple
                    || !styles
                        .and_then(|unit| unit.paint?.scale_origin)
                        .is_some_and(|check| check(p, &n, &b)))
            {
                mark(location, "value.style.transform_origin", true);
            }
            // A container declaration needs inherited invalidation on all its symbol descendants.
            if name != Some("Image")
                && (b.is_style(StyleId::SymbolRendering) || b.is_style(StyleId::SymbolPalette))
            {
                mark(location, &format!("value.{bname}"), true);
            }
            // Several nodes can share a binding. Report its missing link once.
            if let Some(key) = refused_axes.remove(&id) {
                if controls() {
                    mark(AdmissionSite::Binding(id), "style-binding.computed", false);
                    refused_layout += 1;
                } else {
                    mark(AdmissionSite::Binding(id), key, true);
                }
            }
            if SELECT & BOUND_STYLE != 0 && checked.computed && b.is_style(StyleId::OverflowX) {
                // A scroll view can be a cell even when no list binds its own axis.
                // Native frames omit the end padding the list adds at mount.
                let list_parent = || {
                    layout_parent.filter(|&id| p.node(id).node_type == vocab::NodeType::List as u8)
                };
                let invalid_list = if SELECT & links.property_mask & LISTS != 0 {
                    list_parent().is_some_and(|id| lists::cells::pads_rows(p, id))
                } else {
                    name == Some("List") || controls() && list_parent().is_some()
                };
                if invalid_list
                    || clips
                        .and_then(|unit| unit.horizontal_ports)
                        .is_none_or(|check| {
                            !horizontal_ports.get_or_insert_with(|| check(p, &children))[i]
                        })
                {
                    mark(location, "style-binding.computed", false);
                    refused_layout += 1;
                }
            }
            if const { SELECT & support::PLAIN_TEXT_NONE != 0 }
                && rule.is_some()
                && opt_out(&b) == Some(false)
                && !(uikit
                    && links.native.is_some_and(|n| n.selection_groups)
                    && selectable_group(p, node_id, &b))
                && !(apple
                    && links.native.is_some_and(|n| n.selectable_paragraphs)
                    && selection_binding(p, &b)
                    && selectable_text::<SELECT>(p, node_id)
                    && is_leaf(i)
                    && sites::native_paragraph(&opt_outs.mounts, node_id, &mut glyph_sites))
            {
                mark(location, &format!("value.{bname}"), true);
            }
            if SELECT & BOUND_STYLE != 0 && checked.computed && b.kind == BindingKind::Style {
                let grid = b.id == StyleId::GridTemplateColumns as u16;
                let display = b.id == StyleId::Display as u16;
                let filter = SELECT & GUARD_CALLS != 0 && b.id == StyleId::Filter as u16;
                // The block reader checks its own narrower set of root guards and theme names.
                if (display || filter)
                    && checked.block_choice.is_none()
                    && ((checked.themed_display && in_region(n))
                        || !display_scope.is_some_and(|check| {
                            let key = (u128::from(filter) << 96)
                                | (u128::from(n.arm.map_or(u32::MAX, |a| a.0)) << 64)
                                | (u128::from(b.expr.offset) << 32)
                                | u128::from(b.expr.len);
                            let (idx, _) =
                                guard_checked.get_or_insert_with(key, || check(&mut scope, &n, &b));
                            *guard_checked.by_index(idx)
                        }))
                {
                    mark(location, "style-binding.computed", false);
                    refused_layout += 1;
                }
                if (grid && grid_count > 1) || (display && display_count > 1) {
                    mark(location, "style-binding.duplicate-computed", false);
                    duplicate_layout = true;
                }
                if grid {
                    // A wire binding may be shared by nodes in different arms.
                    scan.walk(&code_at(b.expr), |step| {
                        if step.op == Opcode::LoadSlot {
                            let owner = p.slot(SlotsId(step.args[0] as u32)).owner;
                            if owner.is_some_and(|id| {
                                !grid_guard.is_some_and(|check| check(p, n.arm, id))
                            }) {
                                mark(location, "style-binding.computed", false);
                                refused_layout += 1;
                            }
                        }
                    });
                }
            }
            if SELECT & links.property_mask & HIDDEN_TEXT != 0
                && visibility::declaration(&b)
                && (!is_leaf(i) || !opt_outs.hidden_label(&n))
            {
                mark(
                    location,
                    &format!("value.{}", support::VISIBILITY_KEY),
                    true,
                );
            }
        }
    }
    for (ty, count) in node_counts.into_iter().enumerate().filter(|&(_, n)| n != 0) {
        a.count(ordinal("node", catalog::NODES, ty as u16), count, true);
    }
    a.count_str("nodes.arm", arm_nodes, true);
    if !theme::contextual(links) {
        a.count_str("nodes.surface", surface_nodes, true);
    }
    let node = |i: usize| p.node(NodesId(i as u32));
    let layout_parent = |i| parent(&node(i)).map(|n| n.0 as usize);
    let choices = if const { links::positions(SELECT) } {
        choices.as_deref().unwrap()
    } else {
        &[]
    };
    let zero_minima = style_selection::positioned_gaps::<SELECT>(
        choices,
        p,
        links,
        &boxes,
        &children,
        layout_parent,
        |key| a.count_str(key, 1, true),
    );
    if missing_stacking {
        a.count_str(style_selection::paint_order_key::<SELECT>(links), 1, true);
    }
    // Keep the ordinary refusal separate so products without the caption check
    // share the existing row lookup and link none of the alignment proof.
    if SELECT & CENTERED_CAPTION == 0 {
        caption_gaps(&boxes, layout_parent, |_, _| {
            a.count_str("layout.button-text-direction", 1, true)
        });
    }
    style_selection::solver_gaps(
        |i| choices.get(i).copied().flatten().map(|c| c.mask),
        p,
        styles,
        &boxes,
        layout_parent,
        |key| a.count_str(key, 1, true),
    );
    tree_gaps(
        &boxes,
        |i| node(i).parent.map(|n| n.0 as usize),
        p.regions
            .iter()
            .filter_map(|r| r.parent.map(|n| n.0 as usize)),
        supports_colour_roles(links.style_column) && links.property_mask & LITERAL_COLOURS == 0,
        |key| a.count_str(key, 1, true),
    );
    let control_host = controls().then_some(host);
    for (key, &n) in &a.used {
        if (duplicate_layout && key == "style-binding.duplicate-computed")
            || (apple && key == "command.stopPropagation" && code::non_key_stop(p))
            || code::conditional_wheel_veto(p, host, key)
            || !links.supports::<DATA, SELECT>(key, &lookup, p.router.is_some(), control_host)
        {
            a.missing.insert(key.clone(), n);
        }
    }
    if let Some(check) = block_guard.filter(|_| has_block) {
        let choice = |id| binding(id).block_choice;
        check(p, &choice, links.style_column, &mut |id| {
            site(AdmissionSite::Binding(id), "style-binding.computed");
            refused_layout += 1;
        });
    }
    // Count unproved bindings and panels even when host controls supply the style rows.
    a.count_str("style-binding.computed", refused_layout, false);
    // Mount selects windows from SELECT even when a controls host masks them.
    if const { SELECT & WINDOWS != 0 && SELECT & COMPONENTS != 0 } && !p.component_slots.is_empty()
    {
        let mut filled = BTreeSet::new();
        let windows = lists::window_arms(p, &links, &mut filled);
        for slot in &p.component_slots {
            if let Some(list) = slot
                .arm
                .and_then(|a| windows.get(a.0 as usize).copied().flatten())
                .filter(|_| filled.contains(&slot.def))
            {
                site(AdmissionSite::Node(list), "list.window-slot");
                a.count_str("list.window-slot", 1, false);
            }
        }
    }
    // Only unproved children count as missing. The generator also needs the proved uses.
    a.count_str(POSITIONED_VIEWPORT_GEOMETRY, zero_minima, true);
    if SELECT & CENTERED_CAPTION != 0 {
        caption_gaps(&boxes, layout_parent, |button, text| {
            let centered = links.property_mask & CENTERED_CAPTION != 0
                && boxes[button].button()
                && fixed_children(button, 1)
                && is_leaf(text)
                && style_selection::centered_caption(p, button, text, |id| {
                    binding(id).literal.as_ref()
                });
            a.count_str("layout.button-text-direction", 1, centered);
        });
    }
    if let Some((proof, _, bases)) = offsets {
        (proof.record)(bases, &mut a);
    }
    if let Some(columns) = links.selected_columns::<SELECT>() {
        (columns.admit)(p, &mut a);
    }
    #[cfg(any(exact_native, not(exact_core_no_std)))]
    let sheet_host = apple || host == AndroidCanvas;
    #[cfg(exact_native)]
    if let Some(native) = links.native.filter(|_| native_required != 0) {
        native.admit(p, sheet_host, &mut a);
    }
    #[cfg(not(any(exact_native, exact_core_no_std)))]
    if words {
        native_tables::check_sheet_bindings(p, sheet_host, &mut a);
    }
    if DATA
        && !p.fetches.is_empty()
        && needs_failure_records(&a.used)
        && links.fetches.is_some_and(|fetch| fetch.failure.is_none())
    {
        a.count_str("fetches.failure-unlinked", 1, false);
    }
    if (SELECT & STATEFUL == 0 || links.product.is_some())
        && needs_session(p, &a.used, links.opcodes)
    {
        if SELECT & STATEFUL == 0 {
            a.count_str("evaluator.unlinked", 1, false);
        } else if let Some(admits) = links.body.admits.filter(|_| a.missing.is_empty()) {
            for (offset, len, count) in code_counts.iter_pairs() {
                if len != 0 && !admits(&code_at(Code { offset, len })) {
                    a.count_str("evaluator.body-unlinked", count, false);
                }
            }
        }
    }
    Ok(state::delivered::admitted::<SELECT>(p, &links, a))
}
