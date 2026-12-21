//! A stateful mount builds the graph and installs its first settled transaction.
use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn boot_admitted<const DATA: bool, const SELECT: u32, const CARRY: bool>(
    admitted: &Admitted<DATA, SELECT>,
    #[allow(unused_mut)] mut inputs: exact_core::layout_seam::SessionInputs,
    space: Constraints,
    location: &str,
    now_ms: f64,
    launch_rooted: Option<crate::LaunchRoute>,
    split_geom: exact_core_eval::routes::ViewportGeometry,
    host_facts: Option<exact_core_data::host_facts::HostFacts>,
    kept_seed: Option<&exact_core_data::kept::KeptImage>,
    carry: Option<&mut terminal_reload::CarrySeed<'_>>,
) -> Result<Session<DATA, SELECT>, String> {
    let (plan, links, used) = (&admitted.plan, admitted.links, &admitted.used);
    let p = &**plan;
    launchable(now_ms, links)?;
    #[cfg(exact_tier2_text)]
    let (override_driver, shaper_hook) =
        (inputs.driver_instance.take(), inputs.shaper_attach.take());
    #[cfg(not(exact_tier2_text))]
    let override_driver: Option<Box<dyn exact_core::layout_seam::LayoutDriver>> = None;
    let points = inputs
        .viewport_points
        .unwrap_or([space.width as f32 / 64., space.height as f32 / 64.]);
    let insets = inputs.insets;
    let initial_env = inputs.layout_env;
    let mut viewport_sample = initial_env.as_ref().map_or_else(
        || exact_core_data::viewport::Sample {
            points,
            safe_area: [
                insets[0] as f32 / 64.0,
                insets[1] as f32 / 64.0,
                insets[2] as f32 / 64.0,
                insets[3] as f32 / 64.0,
            ],
            ..exact_core_data::viewport::Sample::from_points(points)
        },
        exact_core_data::viewport::Sample::from_env,
    );
    viewport_sample.preferences = inputs.viewport_preferences;
    let viewport_sample = viewport_sample.with_host_body(
        links.admission_host().uikit_viewport(links.style_column),
        inputs.body.points(),
    );
    let mut session = Session {
        plan: plan.clone(),
        now_ms,
        journal: Vec::new(),
        core: inputs.with_links(
            if SELECT & crate::BORDERS != 0 {
                links.styles.and_then(|s| s.borders)
            } else {
                None
            },
            root_font::readers::<SELECT>(links, used),
        ),
        styles: None,
        state: MountedState::default(),
        mounted: Sites::default(),
        pending_views: None,
    };
    let core = &mut session.core;
    if let Some(enable) = links.styles.and_then(|unit| unit.insets) {
        if let Some(env) = initial_env {
            exact_core::layout_seam::enable_layout_env(core, env);
        } else {
            enable(core, insets);
        }
    }
    if let Some(resolve) = links.styles.and_then(|s| s.font_math) {
        core.link_font_calculations(resolve, viewport_sample.points);
    }
    let driver = selection::build_layout_driver(
        p,
        links,
        override_driver,
        #[cfg(exact_tier2_text)]
        shaper_hook,
    )?;
    core.set_layout_driver(driver);
    let (order, marker) = translate::schedule(p, links.regions);
    let stateful_flag = needs_session(p, used, links.opcodes);
    if SELECT & crate::MOUNTED_STYLE != 0 {
        session.styles = crate::baked::mount_operands(&session.plan, links, stateful_flag);
        if let Some(paint) = session.styles.as_ref().and_then(|s| s.paint()) {
            if !p.theme.is_empty() && links.theme.is_some_and(|t| t.batch.is_some()) {
                paint.warm(p, &order);
            }
            if let Some(link) = paint.link_body {
                link(paint, p, core, &order);
            }
        }
    }
    let layout = translate::scene::<SELECT>(
        p,
        space,
        links.lookup::<SELECT>(),
        &mut Default::default(),
        links,
        stateful_flag,
        &order,
    )?;
    if SELECT & crate::STATEFUL == 0 || !stateful_flag {
        session.mounted.names = core
            .boot_named(&layout, |i| {
                p.node(order[i])
                    .bindings
                    .iter()
                    .any(|b| p.binding(b).kind == exact_plan::BindingKind::Prop)
            })
            .map_err(crate::boot_refused)?;
        return Ok(session);
    }
    stateful::<DATA, SELECT, CARRY>(
        session,
        admitted,
        &order,
        marker,
        &layout,
        location,
        viewport_sample,
        launch_rooted,
        split_geom,
        host_facts,
        carry,
        kept_seed,
    )
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn stateful<const DATA: bool, const SELECT: u32, const CARRY: bool>(
    mut session: Session<DATA, SELECT>,
    admitted: &Admitted<DATA, SELECT>,
    order: &[exact_plan::NodesId],
    marker: Option<(exact_plan::NodesId, usize)>,
    layout: &[u8],
    location: &str,
    viewport_sample: exact_core_data::viewport::Sample,
    launch_rooted: Option<crate::LaunchRoute>,
    split_geom: exact_core_eval::routes::ViewportGeometry,
    host_facts: Option<exact_core_data::host_facts::HostFacts>,
    mut carry: Option<&mut terminal_reload::CarrySeed<'_>>,
    kept_seed: Option<&exact_core_data::kept::KeptImage>,
) -> Result<Session<DATA, SELECT>, String> {
    let (links, used) = (admitted.links, &admitted.used);
    let plan = session.plan.clone();
    let p = &*plan;
    let now_ms = session.now_ms;
    let core = &mut session.core;
    let mut journal = Vec::new();
    let (routes, router) = if p.router.is_some() {
        let link = links.routes.ok_or("link the declared router")?;
        let launch = launch_rooted.unwrap_or(link.launch);
        let (table, initial) = (link.operations.mount)(launch, p, location)?;
        let routes = table.as_ref().borrow();
        #[cfg(not(exact_core_product))]
        let initial = admitted
            .reload_router
            .as_deref()
            .map_or(initial, |r| (link.operations.reload_value)(routes, r));
        // The launch router is installed by the check every later router passes.
        if !link.admits(p, routes, &initial) {
            return Err("the route link refuses the launch router".into());
        }
        journal.extend(routes.launch_refusal().map(String::from));
        (Some((table, link)), Some(initial))
    } else {
        (None, None)
    };
    let lower = links.body.lower;
    let evaluator = links.run.ok_or("link the evaluator for a stateful plan")?;
    let failure_readers = if DATA && used.contains_key("opcode.FailureResource") {
        data::failure_readers(p)
    } else {
        Vec::new()
    };
    let pages = if DATA && SELECT & crate::PAGINATED != 0 {
        p.resource_pages.len()
    } else {
        0
    };
    let resource_slots = if DATA {
        p.resources.len() * 4 + pages * exact_core_data::PAGE_CELLS + failure_readers.len()
    } else {
        0
    };
    let mutations = delivered::mutations::<DATA, SELECT>(p);
    let (root_order, dependent_joins) = crate::code::derive_order::<DATA, SELECT>(
        p,
        DATA && links.data.is_some_and(|d| d.members)
            && used.get("resources.each").is_some_and(|&n| n > 1),
    )?;
    // Owned slots live in their instances. A settled derive defines one cell
    // even when it aliases a slot, while an at-read body defines none.
    let roots = p.slots.iter().filter(|s| s.owner.is_none()).count();
    let (settled, settled_len) = p
        .derives
        .iter()
        .enumerate()
        .filter(|(_, d)| !d.unsettled)
        .fold((0, 0), |(n, _), (i, _)| (n + 1, i + 1));
    core.reserve_cells(roots + settled + resource_slots + mutations * 2)
        .map_err(|e| format!("{e:?}"))?;
    let (geometry, data) = if DATA && crate::uses_data(p, used) {
        let link = links.data.ok_or("link the declared sources")?;
        let samples = geometry::Samples::new(p, link.geometry)?;
        let book = (link.lower)(
            p,
            lower,
            links.fetches,
            failure_readers,
            &dependent_joins,
            link.viewport.map(|v| (v, viewport_sample)),
            link.terminal_surface,
            link.host_facts,
        )?;
        (samples, Some(book))
    } else {
        (None, None)
    };
    let mut state = State {
        #[cfg(not(exact_core_no_std))]
        settings: admitted.settings.clone(),
        plan: Some(plan.clone()),
        settled_ms: now_ms,
        now_ms,
        routes,
        split_geometry: (p.router.is_some()).then_some(split_geom),
        run: Some(evaluator),
        theme: links.theme,
        columns: links.selected_columns::<SELECT>(),
        derives: vec![None; settled_len],
        mutation_start: p.slots.len() + resource_slots,
        graph: Bindings::new(p.slots.len() + settled + resource_slots + mutations * 2),
        bodies: Bodies::new(lower),
        order_members: !dependent_joins.is_empty(),
        schedule: DATA && SELECT & crate::SCHEDULED != 0 && links.data.is_some_and(|d| d.schedule),
        geometry,
        data,
        live_times: links
            .selected_columns::<SELECT>()
            .filter(|_| used.contains_key("prop.datetime") || used.contains_key("prop.start"))
            .map(|columns| {
                Box::new(crate::live_time::LiveTimes::new(
                    columns,
                    host_facts.as_ref(),
                ))
            }),
        kept_seed: kept_seed
            .filter(|k| DATA && !k.entries.is_empty())
            .map(|k| Box::new(k.clone())),
        ..State::default()
    };
    // A slot initializer can read the locale before its row exists. The launch
    // sample is available here even when the plan has no host resources.
    let mut changes = BTreeMap::new();
    let (locale, _) = state.stage_host_facts::<DATA>(p, host_facts);
    if let Some((slot, table)) = locale {
        changes.insert(slot.0 as usize, Value::str(table));
    }
    if CARRY {
        if let Some(seed) = carry.as_deref_mut() {
            seed.boot_inits.reserve(p.slots.len());
            state.open_modals = terminal_reload::filter_open_modals(p, &seed.carry.open_modals);
            if DATA {
                if let Some(book) = state.data.as_deref_mut() {
                    exact_core_data::terminal_reload::set_initial_terminal_surface(
                        book,
                        seed.carry.surface.clone(),
                    );
                }
            }
        }
    }
    #[cfg(not(exact_core_no_std))]
    if DATA && links.data.is_some_and(|d| d.accounts) {
        if let Some(data) = state.data.as_mut() {
            let _ = data.enable_accounts();
        }
    }
    let guard_res = match state.routing() {
        Some((_, link)) => (link.operations.lower)(p, &mut state, lower)?,
        None => BTreeSet::new(),
    };
    for (i, row) in p.slots.iter().enumerate() {
        if row.owner.is_some() || row.late {
            if let Some(seed) = carry.as_deref_mut().filter(|_| CARRY) {
                seed.boot_inits.push(None);
            }
            if row.owner.is_some() {
                state.graph.slots.push(Source {
                    cell: None,
                    value: Value::Unit,
                });
            } else {
                state
                    .graph
                    .source(core, Value::Unit)
                    .map_err(|e| format!("{e:?}"))?;
            }
            continue;
        }
        let mut scope = Image::<DATA>::new(&state, &changes);
        let mut value = if Some(SlotsId(i as u32)) == p.router {
            router.clone().ok_or("missing route table")?
        } else if let Some(value) = restored_setting(p, &state, i) {
            value
        } else if let Some(value) = changes.get(&i) {
            value.clone()
        } else {
            evaluator(&lower(&p.code_at(row.init))?, p, &mut scope)
                .map_err(|e| format!("slot {i}: {e:?}"))?
        };
        journal.append(&mut scope.turn.journal);
        if !value.conforms(p, row.ty) {
            if value.typed(p, row.ty) {
                let name = p.str(row.name);
                return Err(format!(
                    "slot `{name}` initialized with a number that is not finite"
                ));
            }
            return Err(format!("slot {i} initializer violates its declared type"));
        }
        if let Some(seed) = carry.as_deref_mut().filter(|_| CARRY) {
            let carryable = terminal_reload::is_carryable_root_slot(p, SlotsId(i as u32));
            seed.boot_inits.push(carryable.then(|| value.clone()));
            if carryable {
                let name = p.str(row.name);
                if let Some((_, old_ty, live_val)) =
                    seed.carry.root_slots.iter().find(|(n, _, _)| n == name)
                {
                    if terminal_reload::types_compatible(&seed.carry.old_plan, *old_ty, p, row.ty)
                        && live_val.conforms(p, row.ty)
                    {
                        seed.report.carried_slots.push(name.to_owned());
                        value = live_val.clone();
                    } else {
                        seed.report.reset_slots.push(name.to_owned());
                    }
                }
            }
        }
        state
            .graph
            .source(core, value)
            .map_err(|e| format!("{e:?}"))?;
    }
    if DATA {
        data::sources::<SELECT>(&mut state, core, pages, mutations)?;
    }
    let mut questions = BTreeMap::new();
    let mut alias_cells = Vec::new();
    let mut eval_root_derive = |index: usize,
                                state: &mut State,
                                questions: &BTreeMap<usize, exact_core_data::Question>|
     -> Result<(), String> {
        let row = &p.derives[index];
        if row.unsettled {
            return Ok(());
        }
        let derived = if let Some(slot) = direct(&p.code_at(row.body), Opcode::LoadSlot)
            .map(SlotsId)
            .or_else(|| {
                if SELECT & crate::PAGINATED != 0 {
                    append::alias(p, index)
                } else {
                    None
                }
            }) {
            lower(&p.code_at(row.body))?;
            let cell = core
                .derive(Expr::Read(
                    state.graph.slots[slot.0 as usize]
                        .cell
                        .ok_or("root derive reads an owned slot")?,
                ))
                .map_err(|e| format!("{e:?}"))?;
            alias_cells.push(cell);
            Derived {
                slot,
                alias: Some(
                    if SELECT & crate::PAGINATED != 0 && slot.0 as usize >= p.slots.len() {
                        Alias::Projection
                    } else {
                        Alias::Slot
                    },
                ),
            }
        } else {
            let name = p.str(row.name);
            let mut body = lower(&p.code_at(row.body))?;
            let mut image = Image::<DATA>::new(state, &changes);
            image.questions = Some(questions);
            if state.order_members {
                image.deriving = index as u32;
            }
            let patched = const { DATA && SELECT & crate::PAGINATED != 0 }
                && append::lengths(p, &p.code_at(row.body), &mut body, image.deriving);
            let value =
                evaluator(&body, p, &mut image).map_err(|e| format!("derive {name}: {e:?}"))?;
            if !value.conforms(p, row.ty) {
                if value.typed(p, row.ty) {
                    return Err(format!("derive `{name}` holds a number that is not finite"));
                }
                return Err(format!("derive {name} violates its declared type"));
            }
            journal.append(&mut image.turn.journal);
            let reads = image.reads;
            let slot = SlotsId(
                state
                    .graph
                    .source(core, value)
                    .map_err(|e| format!("{e:?}"))?,
            );
            if !reads.is_empty() {
                if patched {
                    state
                        .patched_bodies
                        .insert(state.graph.bindings.len(), body.into());
                }
                state.graph.subscribe(Binding {
                    target: Destination::Derive(slot, row.ty, DerivesId(index as u32)),
                    body: (),
                    reads,
                });
            }
            Derived { slot, alias: None }
        };
        state.derives[index] = Some(derived);
        Ok(())
    };
    let seed_resource = |state: &mut State,
                         questions: &mut BTreeMap<usize, exact_core_data::Question>,
                         res: usize|
     -> Result<(), String> {
        data::boot_question::<SELECT>(p, state, &changes, questions, res)?;
        if let (Some(kept), Some(exact_core_data::Question::Ask { args, .. })) =
            (kept_seed, questions.get(&res))
        {
            if let Some(val) = kept.match_resource(p, res, args) {
                let v_idx = exact_core_data::cell(p, res, exact_core_eval::ResourcePart::Value);
                state.graph.slots[v_idx].value = val;
            }
        }
        Ok(())
    };
    if state.route_guards.is_empty() {
        for index in root_order {
            if DATA && index >= p.derives.len() {
                let res_idx = index - p.derives.len();
                seed_resource(&mut state, &mut questions, res_idx)?;
                if CARRY {
                    if let (Some(seed), Some(exact_core_data::Question::Ask { args, .. })) =
                        (carry.as_deref_mut(), questions.get(&res_idx))
                    {
                        if let Some(val) =
                            terminal_reload::match_carried_resource(seed.carry, p, res_idx, args)
                        {
                            let v_idx = exact_core_data::cell(
                                p,
                                res_idx,
                                exact_core_eval::ResourcePart::Value,
                            );
                            state.graph.slots[v_idx].value = val.clone();
                            seed.report.carried_resources += 1;
                        }
                    }
                }
                continue;
            }
            eval_root_derive(index, &mut state, &questions)?;
        }
    } else {
        // 3-phase guarded boot (`LLP 1212.001` D1/D2):
        // Phase 1: evaluate R(guard) boot questions and non-router root derives.
        let router_slot_idx = p.router.map(|s| s.0);
        let hold_slot_idx = p.route_hold_slot().map(|s| s.0);
        let mut deferred_derives = BTreeSet::new();
        let mut deferred_order = Vec::new();
        for index in root_order {
            if DATA && index >= p.derives.len() {
                let res = index - p.derives.len();
                if guard_res.contains(&res) {
                    seed_resource(&mut state, &mut questions, res)?;
                } else {
                    deferred_order.push(index);
                }
                continue;
            }
            let row = &p.derives[index];
            let bytes = p.code_at(row.body);
            let mut reader = exact_plan::bytes::Reader::new(&bytes);
            let mut depends_post_guard = false;
            while !reader.is_empty() {
                let Ok((op, args)) = exact_core_eval::instruction(&mut reader) else {
                    break;
                };
                let operand = args.first().copied().unwrap_or(0) as u32;
                let hits = match op {
                    Opcode::LoadSlot => {
                        Some(operand) == router_slot_idx || Some(operand) == hold_slot_idx
                    }
                    Opcode::LoadDerive => deferred_derives.contains(&(operand as usize)),
                    Opcode::LoadResource
                    | Opcode::PendingResource
                    | Opcode::FailedResource
                    | Opcode::CurrentResource
                    | Opcode::HasMoreResource
                    | Opcode::CappedResource
                    | Opcode::PendingMoreResource
                    | Opcode::FailedMoreResource
                    | Opcode::FailureMoreResource => !guard_res.contains(&(operand as usize)),
                    _ => false,
                };
                if hits {
                    depends_post_guard = true;
                    break;
                }
            }
            if depends_post_guard {
                deferred_derives.insert(index);
                deferred_order.push(index);
            } else {
                eval_root_derive(index, &mut state, &questions)?;
            }
        }
        // Phase 2: enforce route guards (Allow / Hold / Redirect) before router-dependent work.
        let (_, link) = state.routing().ok_or("link the guarded router")?;
        let writes =
            (link.operations.guards)(p, &state, &changes, &state.settled_guard_resources, true)
                .ok_or("route guard redirect refused at boot")?;
        for (index, value) in writes.slots.into_iter().flatten() {
            state
                .graph
                .slots
                .get_mut(index)
                .ok_or("missing guard slot")?
                .value = value;
        }
        // Phase 3: evaluate remaining router-dependent derives and lifted `each` resources.
        for index in deferred_order {
            if DATA && index >= p.derives.len() {
                seed_resource(&mut state, &mut questions, index - p.derives.len())?;
                continue;
            }
            eval_root_derive(index, &mut state, &questions)?;
        }
    }
    for (i, row) in p.slots.iter().enumerate() {
        if !row.late {
            continue;
        }
        let mut scope = Image::<DATA>::new(&state, &changes);
        scope.questions = Some(&questions);
        let value = if let Some(value) = restored_setting(p, &state, i) {
            value
        } else {
            evaluator(&lower(&p.code_at(row.init))?, p, &mut scope)
                .map_err(|e| format!("slot {i}: {e:?}"))?
        };
        journal.append(&mut scope.turn.journal);
        if !value.conforms(p, row.ty) {
            return Err(format!("slot {i} initializer violates its declared type"));
        }
        state.graph.slots[i].value = value;
    }
    if const { SELECT & crate::TIMERS != 0 } {
        timers::init::<DATA>(p, lower, &mut state, &questions)?;
    }
    let mut links = links;
    let headers = crate::baked::sheet_headers::<SELECT>(session.styles.as_deref());
    let refused_style = crate::field::RefusedStyle::default();
    let paint = session.styles.as_ref().and_then(|s| s.paint());
    let publish_row = crate::field::repeated::<SELECT>(
        p,
        links.selected_columns::<SELECT>(),
        session.styles.as_deref(),
        links.regions.and_then(|r| r.descriptions),
        &refused_style,
    );
    let mut region = if let Some((parent, cut)) = marker {
        let link = links.regions.ok_or("link the declared region")?;
        let columns = links.selected_columns::<SELECT>();
        let has_lists = used.contains_key("node.List");
        let select_lists = has_lists && SELECT & links.property_mask & crate::LISTS != 0;
        let template = if select_lists {
            Some(crate::regions::shape::<true, SELECT> as crate::regions::RegionTemplate)
        } else if SELECT & links.property_mask & crate::IMAGES != 0 {
            Some(crate::regions::shape::<false, SELECT> as crate::regions::RegionTemplate)
        } else {
            None
        };
        let program = (link.lower)(p, lower, links.styles, columns, template)?;
        let (mut link, program) = if select_lists {
            crate::lists::cells::select(p, &links, link, program)
        } else {
            (link, program)
        };
        let window_link = if const { SELECT & crate::WINDOWS != 0 } {
            crate::tabs::window_link(crate::lists::cells::authored(program.as_ref()))
        } else {
            None
        };
        let contextual = crate::theme::contextual(links);
        let windowed = has_lists
            && windowed_parent::<SELECT>(p, parent)
            && !(contextual && crate::lists::fallback_eager(p, parent, &links));
        let direct = windowed && window_link.is_none();
        if direct {
            link = list::select(p, parent, link);
        }
        links.regions = Some(link);
        let mut image = Image::<DATA>::new(&state, &changes);
        image.questions = Some(&questions);
        let keyed = link
            .kept
            .and_then(|k| (k.rows)(program.as_ref()))
            .filter(|_| !windowed || direct);
        let regions = if const { SELECT & crate::WINDOWS != 0 } && has_lists && !direct {
            crate::lists::window_regions(p, &links)
                .map(|(i, _)| i)
                .collect()
        } else {
            BTreeSet::new()
        };
        let positions =
            (keyed.is_some() || !regions.is_empty()) && used.contains_key("opcode.LoadIndex");
        let base = link.kept.map(|links| {
            rows::Program::new(&state, links, program.as_ref(), positions, &publish_row)
        });
        let unwritten = LocalWrites::new();
        image.siblings = keyed.is_none().then(Box::default);
        let mut render = |sites: Option<&core::cell::RefCell<_>>| {
            let hook = list::forest::row_hook::<SELECT>(sites);
            let rows = base.map(|row| rows::Program { hook, ..row });
            MountedRegion::whole(
                p,
                link.render,
                program.as_ref(),
                rows.as_ref(),
                keyed,
                &mut image,
                &Instances::default(),
                &unwritten,
            )
            .map_err(|e| e.message(p))
        };
        // Keep the renderer's vtable and the pending windows' destructors behind the same link.
        let ((rows, live, kept), windows) =
            if const { SELECT & crate::WINDOWS != 0 } && !regions.is_empty() {
                let windows = Windows::new(regions, state.graph.clock_source() + 1, window_link);
                let unchanged = BTreeSet::new();
                let sites = core::cell::RefCell::new(windows.sites(
                    base.expect("window link"),
                    &unchanged,
                    &unwritten,
                    None,
                ));
                let rendered = render(Some(&sites))?;
                let landing = sites.into_inner().into_landing();
                (
                    rendered,
                    Some(Box::new((windows, landing)) as Box<dyn core::any::Any>),
                )
            } else {
                (render(None)?, None)
            };
        journal.append(&mut image.turn.journal);
        Some((
            parent,
            cut,
            rows,
            program,
            Subscriptions::new(image.reads, image.siblings),
            live,
            kept,
            positions,
            windows,
        ))
    } else {
        None
    };
    let mut owner = None;
    let table = text_opcode_table();
    let layout = PlanLoader::load(layout, &table).map_err(|e| format!("{e:?}"))?;
    let mut mounted = Sites::new(p, lower)?;
    let mut fields = Vec::with_capacity(order.len());
    for &id in order {
        let mut bindings = Vec::new();
        for index in p.node(id).bindings.iter() {
            let b = p.binding(index);
            let Some(field) = crate::rule_of(&b, links.selected_columns::<SELECT>())
                .or_else(|| {
                    (p.surface == "terminal")
                        .then(|| crate::terminal::lookup(&crate::binding_name(&b)))
                        .flatten()
                })
                .or_else(|| crate::theme::lookup_extra::<SELECT>(links, &crate::binding_name(&b)))
                .and_then(|r| {
                    if matches!(r, crate::support::Lower::ControlType)
                        && (crate::theme::contextual(links)
                            || (SELECT & crate::PROPERTY_WORDS != 0
                                && links.selected_columns::<SELECT>().is_some()
                                && p.node(id).node_type == crate::vocab::NodeType::TextInput as u8))
                    {
                        crate::theme::dynamic_control_field(p, &b)
                    } else {
                        r.field(b.written)
                    }
                })
            else {
                continue;
            };
            let paint = matches!(field, Field::HostStyle(_));
            if paint && crate::literal_value(p, &b).is_some() {
                continue;
            }
            let mut body = lower(&p.code_at(b.expr))?;
            let mut image = Image::<DATA>::new(&state, &changes);
            let patched = const { DATA && SELECT & crate::PAGINATED != 0 }
                && append::lengths(p, &p.code_at(b.expr), &mut body, image.deriving);
            image.questions = Some(&questions);
            let value = match evaluator(&body, p, &mut image) {
                Err(e) if e.refused() && field.unsets_on_refusal() => None,
                v => Some(v.map_err(|e| format!("binding {}: {e:?}", index.0))?),
            };
            let patched_body = patched.then(|| alloc::rc::Rc::<[Step]>::from(body));
            journal.append(&mut image.turn.journal);
            let forms = if SELECT & crate::BOUND_STYLE != 0
                && (paint || matches!(field, Field::Style(..)))
                && crate::code::Scan::scalar(&p.code_at(b.expr)).is_none()
            {
                Some(
                    links
                        .styles
                        .ok_or("link the computed style")?
                        .prepare(p, &b, paint)
                        .ok_or_else(|| {
                            format!(
                                "unrepresented style alternative for {}",
                                crate::binding_name(&b)
                            )
                        })?,
                )
            } else {
                None
            };
            field.push_binding(
                &mut bindings,
                (field, value, patched_body, image.reads, forms, index),
            );
        }
        fields.push(bindings);
    }
    let mut boot_trap = None;
    let publish = |turn: &mut Turn<'_>| {
        for &cell in &alias_cells {
            turn.retain(cell, RootKind::Settlement)?;
        }
        turn.execute_mounted(&layout, &table, VmBudget::default(), |turn, index, site| {
            let id = order[index];
            let bindings = &mut fields[index];
            let node = p.node(id);
            let control = (node.node_type == crate::vocab::NodeType::Control as u8)
                .then(|| crate::sites::literal_prop(p, &node, crate::vocab::PropId::Type))
                .flatten();
            mounted.mount(p, site, id, control)?;
            if let Some(style) = headers.and_then(|lookup| lookup(id.0)) {
                turn.set_layout_style(site, style)?;
            }
            for (field, value, patched_body, reads, forms, binding) in bindings.drain(..) {
                let target = if let Some(forms) = forms {
                    let style = StyleTarget(site, field, forms, index as u32 + 1, binding);
                    style.publish(p, paint, turn, value.as_ref(), &mut journal, &refused_style)?;
                    Destination::Style(Box::new(style))
                } else {
                    let value = match links.theme {
                        Some(t) => value.map(|v| (t.themed)(p, field, v)),
                        None => value,
                    };
                    if let Err(err) = crate::field::publish::<SELECT>(
                        p,
                        links.selected_columns::<SELECT>(),
                        field,
                        turn,
                        &mut mounted.names,
                        site,
                        value.as_ref(),
                        Some(&mut journal),
                    ) {
                        if !(links.property_mask & crate::CONTROLS != 0
                            && matches!(err, CoreFault::MalformedStyle))
                        {
                            return Err(err);
                        }
                    }
                    Destination::Property(site, field, binding)
                };
                if !reads.is_empty() {
                    if let Some(body) = patched_body {
                        state
                            .patched_bodies
                            .insert(state.graph.bindings.len(), body);
                    }
                    state.graph.subscribe(Binding {
                        target,
                        body: (),
                        reads,
                    });
                }
            }
            if let Some((parent, cut, ..)) = &region {
                if order[index] == *parent {
                    owner = Some(site);
                }
                if index + 1 == *cut {
                    (links.regions.ok_or(CoreFault::InvalidPlan)?.tree.attach)(
                        turn,
                        owner.ok_or(CoreFault::InvalidPlan)?,
                    )?;
                }
            }
            Ok(())
        })?;
        if let Some((_, cut, rows, program, reads, mut live, kept, positions, windows)) =
            region.take()
        {
            let parent = owner.ok_or(CoreFault::InvalidPlan)?;
            let region_links = links.regions.ok_or(CoreFault::InvalidPlan)?;
            let program = match windows {
                Some(pending) if const { SELECT & crate::WINDOWS != 0 } => {
                    let (mut windows, landing) = *pending
                        .downcast::<(Windows, list::forest::Landing)>()
                        .expect("pending windows");
                    let kept = region_links.kept.ok_or(CoreFault::InvalidPlan)?;
                    let row_program =
                        rows::Program::new(&state, kept, program.as_ref(), positions, &publish_row);
                    let (unchanged, unwritten) = (BTreeSet::new(), LocalWrites::new());
                    let mut sites = windows
                        .sites(row_program, &unchanged, &unwritten, None)
                        .resume(landing);
                    sites.place(turn, parent, rows, &Instances::default(), &mut live, None)?;
                    let mut image = Image::<DATA>::new(&state, &changes);
                    image.questions = Some(&questions);
                    let patch =
                        sites.stage(true, p, turn, &mut image).map_err(
                            |failure| match failure {
                                rows::Failure::Trap(trap) => {
                                    boot_trap = Some(trap);
                                    CoreFault::InvalidPlan
                                }
                                rows::Failure::Fault(fault) => fault,
                            },
                        )?;
                    patch.install(&mut windows);
                    journal.append(&mut image.turn.journal);
                    Box::new(list::forest::Payload { program, windows })
                }
                _ => {
                    (region_links.tree.reconcile)(
                        turn,
                        parent,
                        rows,
                        &Default::default(),
                        &mut live,
                        None,
                        &publish_row,
                    )?;
                    program
                }
            };
            let kept = kept.map(|(links, mut k)| {
                (links.fns.placed)(k.as_mut(), turn, parent);
                (links, k)
            });
            state.region = Some(MountedRegion {
                render: region_links.render,
                tree: region_links.tree,
                descriptions: region_links.descriptions,
                kept_links: region_links.kept,
                #[cfg(not(exact_core_product))]
                hostless_lists: region_links.hostless_lists,
                uikit: links.admission_host().uikit_viewport(links.style_column),
                live,
                program,
                position: RegionPosition { parent, cut },
                row_names: Default::default(),
                reads,
                rows: kept,
                positions,
            });
            if let Err(e) = super::boot_instance_timers::<DATA, SELECT>(p, &mut state, &questions) {
                if let ActionError::Trap(trap) = e {
                    boot_trap = Some(trap);
                }
                return Err(CoreFault::InvalidPlan);
            }
        }
        if let Some(columns) = links.selected_columns::<SELECT>() {
            (columns.store.lines)(turn, &mut journal);
        }
        if p.router.is_some() && used.contains_key("prop.navigationPresentation") {
            state.split_saved_styles.requests = Some(Default::default());
        }
        if !p.route_splits.is_empty() || state.split_saved_styles.requests.is_some() {
            splits::apply_column_styles(p, &mut state, router.as_ref(), turn, split_geom)?;
        }
        let live_times = if let Some(lt) = state.live_times.as_deref() {
            let (next, _) = lt.stage(turn, &mut mounted.names, state.now_ms, &lt.context)?;
            Some(Box::new(next))
        } else {
            None
        };
        let work = if DATA {
            state
                .data
                .as_mut()
                .map(|data| {
                    data.prepare(p, turn, questions, None, &|i| {
                        data::root_reads(&state.graph, None, i)
                    })
                })
                .transpose()?
        } else {
            None
        };
        Ok((work, live_times))
    };
    let baked = session.styles.as_ref().and_then(|s| s.values());
    let (work, live_times) = core
        .turn(|turn| turn.with_baked_styles(baked, publish))
        .map_err(|verdict| {
            if let Some(exact_plan::BindingsId(binding)) = refused_style.get() {
                return crate::style_refusal(p, binding);
            }
            boot_trap.map_or_else(|| crate::boot_refused(verdict), |trap| trap.message(p))
        })?;
    if let Some(live_times) = live_times {
        state.live_times = Some(live_times);
    }
    if let (true, Some(work)) = (DATA, work) {
        state
            .data
            .as_mut()
            .expect("prepared resource work")
            .install(work, state.now_ms);
    }
    if DATA && SELECT & delivered::DELIVERED != 0 {
        delivered::named(&mut state, p, links.property_mask);
    }
    #[cfg(test)]
    {
        state.alias_cells = alias_cells;
    }
    session.state = if const { SELECT & crate::ROOT_FONT != 0 } {
        let forward = links.property_mask & crate::CONTROLS != 0;
        let font = crate::sets_root_font(used)
            .then(|| root_font::RootFont::new(p, order, core.body_font(), forward));
        MountedState(Some(Box::new((state, font))))
    } else {
        MountedState(Some(Box::new(state)))
    };
    session.mounted = mounted;
    session.journal = once(journal);
    Ok(session)
}

pub(super) fn windowed_parent<const SELECT: u32>(plan: &Plan, parent: exact_plan::NodesId) -> bool {
    if const { SELECT & crate::WINDOWS == 0 } {
        return false;
    }
    crate::lists::enabled(plan, parent)
}

// Apply a valid setting in declaration order, before any dependent initializer,
// route guard or first render. A stale type takes the declared default.
#[inline]
fn restored_setting(plan: &Plan, state: &State, index: usize) -> Option<Value> {
    #[cfg(not(exact_core_no_std))]
    if let Some(store) = &state.settings {
        let row = &plan.slots[index];
        if row.persist && row.owner.is_none() {
            return store
                .load(plan, SlotsId(index as u32))
                .filter(|v| v.conforms(plan, row.ty));
        }
    }
    #[cfg(exact_core_no_std)]
    let _ = (plan, state, index);
    None
}
