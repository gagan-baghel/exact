//! The static web tier: settled Contract trees become documents (LLP 1172.011 E1, E14).
#![forbid(unsafe_code)]

mod activation_cache;
pub(crate) mod active;
pub(crate) use active::events;
mod address_check;
pub(crate) mod admission;
mod agent_manifest;
mod press_haptic;
mod shortcuts;
mod tooltip;
pub use agent_manifest::{build_recorded_with_agent_manifest, build_with_agent_manifest};
mod embed_build;
pub use embed_build::{build_embed, build_recorded_embed};
pub use route_embed::EmbedBuild;
mod app_data;
mod baked_arms;
#[doc(hidden)]
pub use app_data::{rust_snapshot, RustBakeEntry, RustBakeRefusal};
pub(crate) mod assets;
pub(crate) mod binding_elide;
pub(crate) mod bindings;
mod build_entry;
pub(crate) use build_entry::build_for;
pub use build_entry::{
    build, build_dev, build_in_session, build_recorded, build_recorded_with_measure,
    build_recorded_with_test_hooks, build_unmeasured, build_with_cold_entries,
    build_with_page_drawer_for_lab, build_with_test_hooks, check, DevSession,
};
use build_entry::{compile_publication, compile_publication_warned};
pub mod build_record;
pub(crate) mod census;
pub mod chunk_api;
pub(crate) mod commands;
pub(crate) mod component_factories;
mod control;
#[path = "control/emission.rs"]
mod control_emission;
pub(crate) mod css_sheet;
mod delivery;
pub(crate) mod derive;
pub(crate) mod diagnostic;
mod drawing;
#[doc(hidden)]
pub mod drawing_layout;
mod focus;
mod list_hint;
mod list_window;
#[doc(hidden)]
pub use exact_session_host::edit_timing;
pub(crate) mod expr;
mod grouped;
pub(crate) mod head;
mod height_drag;
pub(crate) mod img_dims;
mod keyframes;
pub(crate) mod leaf_updates;
mod list_maximum;
mod live_replies;
pub(crate) mod lowering;
pub(crate) mod markup;
pub(crate) mod media;
pub(crate) mod mode;
pub(crate) mod modules;
pub(crate) mod motion;
pub(crate) mod mutation;
pub(crate) mod native_route;
pub(crate) mod number_rows;
mod option_color;
pub(crate) mod output;
mod output_measure;
pub use output_measure::Measure;
mod paint_edit;
mod paint_ranges;
pub(crate) mod plan;
mod preview;
pub(crate) mod projection;
pub(crate) mod provenance;
#[cfg(test)]
#[path = "../tests/support/record-index.rs"]
pub(crate) mod recorded;
pub(crate) mod region_tx;
pub(crate) mod regions;
pub(crate) mod resource;
mod resource_heading;
pub(crate) mod route_documents;
pub mod route_embed;
mod route_scroll;
pub(crate) mod route_window;
pub(crate) mod routes;
pub mod sanitize;
pub mod sdui;
mod shapes;
pub(crate) mod snapshot;
mod static_pages;
mod tab_keys;
pub(crate) mod test_hooks;
mod texts;
pub(crate) mod tokens;
pub(crate) mod turn_work;
pub(crate) mod tx_lazy;
mod tx_opt;
mod tx_patch;
mod tx_wake;
pub(crate) mod url_inputs;
pub(crate) mod viewport_list;
mod viewport_pointer;
mod visit_writes;
mod wall_time;
pub(crate) mod web_keep;
pub(crate) mod web_persist;
mod window_mode;
pub mod witness;
mod woff2;
pub(crate) mod world;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use exact_diag::Diagnostic;
#[cfg(test)]
use exact_op::Envelope;
use serde_json::json;
use sha2::{Digest, Sha256};

pub use admission::{check_session, check_source};
pub use diagnostic::{build_usage, usage};
pub use provenance::why;
pub use tokens::{Design, SourceEdit, TokenEdit};

#[derive(Clone, Debug)]
pub struct Build {
    pub app: PathBuf,
    pub out: PathBuf,
    pub development: bool,
    /// The id of an existing mount element. The fragment never emits that id.
    pub fragment: Option<String>,
}

enum OpenStage {
    Admit,
    Routes,
    Project(usize, usize),
    Assemble,
    Publish,
}

impl OpenStage {
    fn report(self, options: &Build, census: &census::Census) -> Result<(), Box<Diagnostic>> {
        // The opening host owns the directory containing its publication.
        let Some(dir) = options.out.parent().filter(|_| census.session_selection) else {
            return Ok(());
        };
        let progress;
        let name = match self {
            Self::Admit => "admit web plan",
            Self::Routes => "select routes",
            Self::Project(index, total) => {
                progress = format!("project document {index} of {total}");
                &progress
            }
            Self::Assemble => "assemble documents",
            Self::Publish => "publish",
        };
        exact_session_host::stage::advance(dir, name).map_err(|why| {
            diagnostic::refusal(diagnostic::IO, why, "Check the web session directory").into()
        })
    }
}

#[derive(Default)]
pub(crate) struct Prepared {
    regions: Option<serde_json::Value>,
    reader_policies: Option<(serde_json::Value, Option<String>)>,
    /// Authored statuses of a publication without a route table, which would carry them.
    statuses: BTreeMap<String, u16>,
    files: BTreeMap<String, Vec<u8>>,
    assets: assets::Cache,
    inputs_sha256: String,
    app_data_wasm_sha256: Option<String>,
    app_source_maps: Option<app_data::esm::PrivateMaps>,
    closure: serde_json::Value,
    control_needs: BTreeMap<String, control::Needs>,
    static_route_reasons: BTreeMap<String, native_route::Reason>,
    long_list_hints: BTreeMap<String, list_hint::Hint>,
    warnings: Vec<Diagnostic>,
    layout_warnings: Vec<String>,
    receipt: Option<build_record::Receipt>,
    enumerated_urls: Vec<String>,
    lowering_witness: Option<witness::LoweringWitness>,
}

/// Publication choices for comparing the deferred and full session paths.
#[derive(Clone, Copy)]
pub enum ColdEntries {
    Automatic,
    Full,
    /// Exercise the deferred emitter independently of the production admission rule.
    CompareDeferred,
}

fn finish_edit(
    start: Option<std::time::Instant>,
    stage: &str,
    work: impl FnOnce() -> serde_json::Value,
) {
    if start.is_some() {
        edit_timing::finish(start, stage, work());
    }
}

fn prepare(options: &Build) -> Result<Prepared, Vec<Diagnostic>> {
    prepare_recorded(options, &mut census::Census::default())
}

pub(crate) fn prepare_recorded(
    options: &Build,
    census: &mut census::Census,
) -> Result<Prepared, Vec<Diagnostic>> {
    prepare_checked(options, census, None)
}

type ResolveInput<'a> = dyn FnMut(&Path) -> std::io::Result<PathBuf> + 'a;
type Compiled = (exact_plan::Plan, contract::SourceMap);

pub(crate) fn prepare_checked(
    options: &Build,
    census: &mut census::Census,
    checked: Option<&Compiled>,
) -> Result<Prepared, Vec<Diagnostic>> {
    prepare_for(
        options,
        census,
        None,
        ColdEntries::Automatic,
        drawing::Transport::Worker,
        checked,
        &mut Path::canonicalize,
    )
}

fn prepare_for(
    options: &Build,
    census: &mut census::Census,
    recording: Option<&build_record::Recording<'_>>,
    cold_entries: ColdEntries,
    drawing_transport: drawing::Transport,
    checked: Option<&Compiled>,
    resolve: &mut ResolveInput,
) -> Result<Prepared, Vec<Diagnostic>> {
    let mut router_cache = plan::RouterCache::default();
    let mut prepare = |census: &mut census::Census, entries| {
        prepare_inner(
            options,
            census,
            &mut router_cache,
            recording,
            entries,
            drawing_transport,
            checked,
            resolve,
        )
    };
    let mut result = prepare(census, cold_entries);
    if census.literal_regions
        && (result.is_err() || census.regions.is_none() || !census.refusals.is_empty())
    {
        // The deferred draft has no publication effects. Re-emit through the
        // full session with a fresh census so a refusal cannot change its bytes.
        let previous = std::mem::take(census);
        let reason = if let Some(((site, _, _), refusal)) = previous.refusals.first_key_value() {
            format!("{} ({site})", refusal.message)
        } else if let Err(refusal) = &result {
            refusal.message.clone()
        } else {
            "The navigation bindings emitted no cold activation".into()
        };
        census.asset_cache = previous.asset_cache;
        census.app_bundle = previous.app_bundle;
        census.agent_manifest = previous.agent_manifest;
        census.test_hooks = previous.test_hooks;
        census.compile_session = previous.compile_session;
        #[cfg(test)]
        {
            census.omit = previous.omit;
            census.first_expression_refusal = previous.first_expression_refusal;
            census.seed_release_omissions = previous.seed_release_omissions;
            census.publication_work = previous.publication_work;
            census.scan_route_patterns = previous.scan_route_patterns;
        }
        result = prepare(census, ColdEntries::Full);
        if let Ok(prepared) = &mut result {
            prepared.warnings.push(Diagnostic::new(
                diagnostic::REGION_FALLBACK,
                format!("The full route session is published because the cold emission was refused. {reason}"),
            ));
        }
    }
    match (result, census.refusals.is_empty()) {
        (Ok(prepared), true) => {
            if census.edit_only && !prepared.assets.is_empty() {
                census.asset_cache = Some(std::sync::Arc::new(prepared.assets.clone()));
            }
            Ok(prepared)
        }
        (Err(d), true) => {
            let mut errors = std::mem::take(&mut census.additional_refusals);
            errors.push(*d);
            Err(errors)
        }
        (result, false) => {
            let app = options.app.canonicalize().unwrap();
            let compiled;
            let (plan, map) = if let Some(checked) = checked {
                checked
            } else {
                compiled = compile_publication(&app.join("app.contract"), census)
                    .expect("The emission plan already compiled");
                &compiled
            };
            let mut errors = census.diagnostics(&plan::Plan::new(plan), map, &app);
            if let Err(d) = result {
                errors.push(*d);
            }
            errors.sort_by(|a, b| {
                (&a.id, &a.message, &a.actual).cmp(&(&b.id, &b.message, &b.actual))
            });
            Err(errors)
        }
    }
}

fn prepare_inner(
    options: &Build,
    census: &mut census::Census,
    router_cache: &mut plan::RouterCache,
    recording: Option<&build_record::Recording<'_>>,
    cold_entries: ColdEntries,
    drawing_transport: drawing::Transport,
    checked: Option<&Compiled>,
    resolve: &mut ResolveInput,
) -> Result<Prepared, Box<Diagnostic>> {
    census.development = options.development;
    census.fragment.clone_from(&options.fragment);
    use diagnostic::{input_error, invalid, refusal, INPUT, IO};
    let edit_measure = census.edit_only;
    let timed = || edit_measure.then(edit_timing::start).flatten();
    let app = options.app.canonicalize().map_err(|e| {
        refusal(
            IO,
            format!("Cannot open app: {e}"),
            "Pass an existing app directory",
        )
    })?;
    if let Some(root) = &options.fragment {
        if !static_pages::valid_root(root) {
            return Err(refusal(
                diagnostic::USAGE,
                "The fragment root must be an element id using letters, digits, _ or -",
                "Pass an id beginning with an ASCII letter or _",
            )
            .into());
        }
        census.fragment_mode = Some(format!("--exact-mode-{root}--"));
    }
    let entry = app.join("app.contract");
    let compiled_here;
    let mut layout_warnings = Vec::new();
    let (compiled, map) = if let Some(checked) = checked {
        checked
    } else {
        let compiling = timed();
        let (compiled, map, lw) = compile_publication_warned(&entry, census).map_err(|errors| {
            let mut diagnostics = errors.into_iter().map(|error| {
                diagnostic::compiler_refusal(error, &entry, &app, census.compile_session.as_ref())
            });
            census.additional_refusals.extend(&mut diagnostics);
            Box::new(
                census
                    .additional_refusals
                    .pop()
                    .expect("compiler refused with a diagnostic"),
            )
        })?;

        layout_warnings = lw;
        finish_edit(
            compiling,
            "compile source",
            || json!({"nodes":compiled.nodes.len(),"bindings":compiled.bindings.len()}),
        );
        compiled_here = (compiled, map);
        &compiled_here
    };
    if let Some(unpruned) = map.unpruned() {
        // The emitter checks references across arms, including those the
        // caller's arguments exclude from the published document.
        let mut checking = census::Census::default();
        if let Err(mut refusals) = prepare_for(
            options,
            &mut checking,
            None,
            cold_entries,
            drawing_transport,
            Some(unpruned),
            resolve,
        ) {
            let last = refusals.pop().expect("a refused preparation has a refusal");
            census.additional_refusals.extend(refusals);
            return Err(Box::new(last));
        }
    }
    let reading = timed();
    OpenStage::Admit.report(options, census)?;
    let (admitted, manifest_bytes) = map
        .admitted_manifest()
        .expect("publication holds its admitted manifest");
    if !admitted.declared {
        return Err(refusal(
            IO,
            "Cannot read app.json",
            "Provide the app manifest with its name",
        )
        .into());
    }
    let manifest = &admitted.json;
    if !compiled.mutation_failures.is_empty() {
        return Err(invalid(
            "Static web cannot run a mutation's `on failed(e)` handler",
            "For a web build, use `failed(m)` to display the latest failure and offer a retry button",
        ));
    }
    admission::authored_account(manifest)?;
    census.edit_scheme = match manifest["userInterfaceStyle"].as_str() {
        Some("light") => "light",
        Some("dark") => "dark",
        _ => "light dark",
    };
    let title = manifest["name"]
        .as_str()
        .filter(|v| !v.is_empty())
        .unwrap_or(&admitted.name);
    let lang = match manifest.get("lang") {
        None => "en",
        Some(value) => value.as_str().filter(|s| !s.is_empty()).ok_or_else(|| {
            refusal(
                INPUT,
                "Manifest lang must be a nonempty string",
                "Set lang to the document language",
            )
        })?,
    };
    census.title = title.into();
    finish_edit(
        reading,
        "select admitted manifest",
        || json!({"bytes":manifest_bytes.len()}),
    );
    admission::account_sources(compiled, map, &app, manifest)?;
    let mut addresses = address_check::diagnostics(compiled, map, &app)
        .map_err(input_error("Repair the plan expression or URL template"))?;
    if let Some(last) = addresses.pop() {
        census.additional_refusals = addresses;
        return Err(last.into());
    }
    let authored = compiled;
    let mut compiled = compiled.clone();
    admission::auth::lower(&mut compiled, manifest);
    app_data::delivery(&mut compiled, admitted, !options.development)?;
    admission::authored_data(manifest)?;
    admission::omit_native_hatch_props(&mut compiled);
    grouped::neutral(&mut compiled);
    let reading = timed();
    let compiled_text = map.compiled_sources().collect::<BTreeMap<_, _>>();
    // Reuse the SourceMap's already-loaded sources and design directly instead of
    // re-lexing and re-parsing all `.contract` files via `source_graph_base` (`LLP 1243.001` D3).
    let graph = map.publication_graph();
    if !graph.errors.is_empty() {
        return Err(invalid(
            "The compiler source graph did not resolve",
            "Repair its unresolved source",
        ));
    }
    let editable = census.paint.is_some();
    let selected_design = map.compiled_design();
    let mut editable_inputs = std::collections::BTreeSet::new();
    let mut inputs = BTreeMap::from([("app.json".to_string(), manifest_bytes.to_vec())]);
    let non_app: std::collections::BTreeSet<_> = graph
        .sources
        .iter()
        .filter(|s| {
            matches!(
                s.origin,
                contract::Origin::Builtin | contract::Origin::Pinned(_)
            )
        })
        .map(|s| s.path.as_path())
        .collect();
    for path in graph
        .sources
        .iter()
        .map(|s| s.path.as_path())
        .chain(compiled_text.keys().copied())
        .filter(|path| !non_app.contains(path))
    {
        let name = provenance::input(&app, path)?;
        if editable
            && (path.extension().is_some_and(|ext| ext == "contract")
                || Some(path) == selected_design)
        {
            editable_inputs.insert(name);
        }
        let name = provenance::key(name).into_owned();
        if let std::collections::btree_map::Entry::Vacant(input) = inputs.entry(name) {
            let bytes = match compiled_text.get(path) {
                Some(text) => text.as_bytes().to_vec(),
                None => provenance::read_input(path, input.key())?,
            };
            input.insert(bytes);
        }
    }
    for path in &graph.consulted {
        let Some(name) = provenance::consulted_input(&app, path)? else {
            continue;
        };
        if !compiled_text.contains_key(path.as_path()) {
            editable_inputs.remove(name);
        }
        let name = provenance::key(name).into_owned();
        if let std::collections::btree_map::Entry::Vacant(input) = inputs.entry(name) {
            let bytes = provenance::read_input(path, input.key())?;
            input.insert(bytes);
        }
    }
    finish_edit(
        reading,
        "read input graph",
        || json!({"bytes":inputs.values().map(Vec::len).sum::<usize>()}),
    );
    let comparing = timed();
    let grouped_pointer = if options.fragment.is_none() {
        let grouped = grouped::pointer_checks(&compiled);
        census.pointer = viewport_pointer::lower(&mut compiled);
        if !options.development && census.embed.is_none() {
            census.pointer.lower_sizes(&mut compiled);
        }
        grouped
    } else {
        grouped::PointerChecks::default()
    };
    let pointer_local_insets = projection::styles::reads_local_inset(&census.pointer.css);
    resource::sources::omit_unread_viewport(&mut compiled);
    census.row_markup = None;
    let readers_plan = plan::Plan::new(&compiled);
    let mut replies = live_replies::Replies::read(manifest, &readers_plan, map).map_err(
        input_error("Check the event_streams and web_live_markdown declarations in app.json"),
    )?;
    let mut readers = markup::row::Readers::inspect(&readers_plan, map, &app, &mut replies)?;
    let mut app_module = app_data::esm::AppModule::default();
    let mut app_source_maps = recording
        .filter(|r| r.app_source_maps)
        .map(|_| BTreeMap::new());
    let mut type_warning = None;
    let app_data_wasm_sha256 =
        match resource::sources::preserve_viewport_rows(&mut compiled, |plan| {
            app_data::specialize(
                plan,
                map,
                &app,
                manifest,
                census.test_hooks,
                resolve,
                app_source_maps.as_mut(),
            )
        })? {
            Some(app_data::Input::Owned(module)) => {
                app_module = module;
                None
            }
            Some(app_data::Input::TypeScript(modules, module)) => {
                // bundle_local_esm already checks against the generated local module interfaces.
                if !module.local_imports {
                    type_warning = app_data::types::check(authored, map, &modules)?;
                }
                inputs.extend(modules);
                app_module = module;
                None
            }
            Some(app_data::Input::Wasm(digest)) => Some(digest),
            None => None,
        };
    OpenStage::Routes.report(options, census)?;
    let location_params = routes::location_params(&compiled);
    let location_rows = routes::location_rows(&compiled, &location_params);
    let locations = routes::CheckedLocations::new(&location_rows);
    let mut plan = plan::Plan::new(&compiled);
    readers.check_baked(&plan, &mut replies, map, &app)?;
    plan.facts.replies = replies;
    plan.locations = Some(&locations);
    #[cfg(test)]
    census.observe_routes(&mut plan);
    census.length_stops = bindings::stops::Stops::collect(&plan, map, &graph.sources[0].path);
    plan.facts.development = options.development;
    census.app_id = manifest["app"]["id"].as_str().map(str::to_owned);
    plan.facts.app_id = census.app_id.clone();
    output::check_declared_paths(&plan, manifest)?;
    routes::codec::read_options(&mut plan, manifest)
        .map_err(input_error("Check web route options in app.json"))?;
    census.read_settings(manifest, &plan)?;
    plan.facts.mounted_refs = census.mounted_refs;
    census.web_auth = contract::web_auth(manifest).ok().flatten();
    census.webpage_origin = manifest["app"]["origin"]
        .as_str()
        .or_else(|| manifest["app"]["webpageOrigin"].as_str())
        .map(str::to_owned);
    if commands::selected(&plan).scheme {
        let id = manifest["app"]["id"]
            .as_str()
            .ok_or_else(|| refusal(INPUT, "setScheme needs an app id", "Set app.id in app.json"))?;
        let digest = Sha256::digest(id.as_bytes());
        census.scheme_cookie = Some(commands::SchemeCookie {
            name: format!("exact-scheme-{digest:x}"),
            path: commands::scheme_path(&plan)
                .map_err(input_error("Choose a cookie-safe app base path"))?,
        });
    }
    let standalone = options.fragment.is_none() && census.embed.is_none();
    let collected = assets::collect(
        &plan,
        &app,
        standalone.then_some(manifest),
        census.asset_cache.as_deref(),
        !census.edit_only,
        resolve,
    )
    .map_err(input_error(
        "Check the web settings in app.json and the referenced files under assets/",
    ))?;
    #[cfg(test)]
    {
        census.asset_work = (collected.reads, collected.hashed);
    }
    plan.facts.asset_dims = std::sync::Arc::new(collected.dims());
    plan.facts.asset_urls = std::sync::Arc::new(collected.urls());
    let fonts = projection::styles::font_faces(&plan)
        .map_err(input_error("Use a local font file in the assets directory"))?;
    let mut assets = collected.files;
    let mut external_inputs = BTreeMap::new();
    for (name, value) in map.api_bases() {
        external_inputs.insert(format!("env:{name}"), value.as_bytes().to_vec());
    }
    let snapshot =
        snapshot::Snapshot::read(manifest.get("web"), &app, &mut external_inputs, resolve)?;
    if plan.facts.replies.enabled()
        && (snapshot.is_some()
            || options.fragment.is_some()
            || (plan.router.is_some() || static_pages::has_static_pages(&plan))
                && plan.facts.replies.has_streams())
    {
        return Err(invalid(
            "Live replies require a standalone web entry",
            "Remove snapshots, fragments and routes from the live entry",
        ));
    }
    plan.facts.drawings = drawing::Drawings::read(
        manifest.get("web_drawers"),
        &plan,
        map,
        &app,
        &mut external_inputs,
        &mut assets,
        drawing_transport,
        resolve,
    )
    .map_err(input_error(
        "Rebuild the app-local drawer from the Contract call and declare its fixed memory size",
    ))?;
    census.drawings = plan.facts.drawings.clone();
    world::Worlds::init(
        manifest,
        &mut plan,
        census,
        &app,
        &mut external_inputs,
        &mut assets,
        options.fragment.is_some() || snapshot.is_some(),
    )?;
    modules::Modules::init(manifest, &mut plan, map, &app, census, &mut assets, resolve)?;
    for (file, bytes) in &assets {
        if let Some(path) = file.strip_prefix("exact-app-modules/") {
            external_inputs.insert(format!("modules/web/{path}"), bytes.clone());
        }
    }
    app_module.attach(&mut plan, &mut assets);
    motion::Motion::init(&app, &mut plan, census, &mut assets, &mut external_inputs)
        .map_err(input_error(motion::WASM_FIX))?;
    media::Media::init(&mut plan, census);
    texts::assets(&plan, &mut assets);
    editable_inputs.retain(|name| !external_inputs.contains_key(provenance::key(name).as_ref()));
    inputs.extend(external_inputs);
    let literal_mode =
        !options.development && options.fragment.is_none() && window_mode::bare(&plan).is_some();
    let style_candidate = resource::has_live_style(&plan);
    let previews = preview::Previews::admit(&plan, manifest, map, &app, standalone)?;
    let preview_head = previews.document_head(&mut assets);
    let drag = height_drag::admit(&plan, map, &app, snapshot.is_some())?;
    admission::admit(
        &plan,
        manifest,
        map,
        &app,
        snapshot.is_some(),
        style_candidate || drag,
        census,
    )?;
    let control_mode_css = std::mem::take(&mut census.mode_css);
    let control_paired_paint = census.paired_paint;
    let base_live = (drag || resource::live(&plan, snapshot.is_some())) && !literal_mode;
    grouped::admit(&plan, map, &app, census, &grouped_pointer);
    let viewport_meta = projection::props::viewport_meta(&plan, options.fragment.is_some())
        .map_err(|(site, why)| {
            let mut diagnostic = refusal(
                diagnostic::STATIC,
                why,
                "Give the standalone document one constant viewport policy",
            );
            diagnostic.range = provenance::range(map, site, &app).ok();
            diagnostic
        });
    let mut digest = Sha256::new();
    digest.update(b"exact-static-web-v1\0");
    for (name, bytes) in &inputs {
        digest.update((name.len() as u64).to_le_bytes());
        digest.update(name);
        digest.update((bytes.len() as u64).to_le_bytes());
        digest.update(bytes);
    }
    assets::fingerprint(&mut digest, &collected.fingerprints, &inputs);
    if let Some(wasm) = &app_data_wasm_sha256 {
        digest.update(b"exact-app-data-wasm\0");
        digest.update(wasm.as_bytes());
    }
    digest.update(plan.encode());
    let router_key = digest.clone().finalize().into();
    digest.update([u8::from(options.development)]);
    if census.session_selection {
        digest.update(b"exact-session-selection\0");
    }
    let delivery_canonical =
        delivery::prepare_for_build(&options.app, options.fragment.is_some(), &mut digest)?;
    if census.agent_manifest && options.fragment.is_none() {
        digest.update(b"exact-agent-manifest\0");
    }
    digest.update(options.fragment.as_deref().unwrap_or("").as_bytes());
    let hash = format!("{:x}", digest.finalize());
    finish_edit(
        comparing,
        "plan admission and input digest",
        || json!({"nodes":plan.nodes.len(),"asset_reads":collected.reads,"asset_bytes_hashed":collected.hashed}),
    );
    if let Some(paint) = &mut census.paint {
        let mut environment = Sha256::new();
        for (name, bytes) in &inputs {
            if !editable_inputs.contains(Path::new(name)) {
                environment.update((name.len() as u64).to_le_bytes());
                environment.update(name);
                environment.update((bytes.len() as u64).to_le_bytes());
                environment.update(bytes);
            }
        }
        assets::fingerprint(&mut environment, &collected.fingerprints, &inputs);
        environment.update(app_data_wasm_sha256.as_deref().unwrap_or("").as_bytes());
        let environment = format!("{:x}", environment.finalize());
        census.edit_environment.clone_from(&environment);
        let delta = (|| {
            let current = paint.current.as_ref().ok_or("no retained paint baseline")?;
            let shift = paint
                .shift
                .take()
                .ok_or("edit does not replace one fixed literal")?;
            if snapshot.is_some() {
                return Err("snapshot inputs need settlement");
            }
            current.delta(
                &plan,
                (&environment, &census.pointer.css),
                paint.token,
                paint.author_color.as_deref(),
                shift,
                #[cfg(test)]
                paint.seed,
            )
        })();
        #[cfg(test)]
        {
            paint.fallback = delta.as_ref().err().copied();
        }
        paint.delta = delta.ok();
        paint.draft = Some((compiled.clone(), environment, census.pointer.css.clone()));
        if paint.delta.is_some() {
            return Ok(Prepared {
                inputs_sha256: hash,
                assets: collected.fingerprints,
                ..Prepared::default()
            });
        }
    }
    plan.router_cache = Some(router_cache.for_publication(router_key));
    let comparing = timed();
    census.plan(&plan);
    let enumerated_urls = static_pages::enumerated_urls(&plan)?;
    let receipt = recording
        .map(|options| {
            build_record::Receipt::new(
                options,
                &hash,
                app.clone(),
                inputs,
                &collected.fingerprints,
                app_data_wasm_sha256.as_deref(),
                &plan,
                enumerated_urls.clone(),
            )
        })
        .transpose()?;
    let exact_paths = static_pages::parse_exact_paths(manifest)?;
    let routed = routes::enabled(&plan) && snapshot.is_none();
    if routed {
        regions::admit_stack_entry(&mut plan)?;
    }
    let (mut routes, mut route_table, shells) = if census.embed.is_some() {
        (
            vec![("/".into(), "index.js".into())],
            None,
            Default::default(),
        )
    } else if routed {
        let (routes, table, shells) = routes::documents(&plan, exact_paths)?;
        (routes, Some(table), shells)
    } else {
        (routes::literal_documents(&plan)?, None, Default::default())
    };
    if let Some(table) = &mut route_table {
        head::populate_cold_urls(&plan, manifest, &mut routes, &shells, table)
            .map_err(|(code, why, fix)| refusal(code, why, fix))?;
    }
    if let Some(snapshot) = &snapshot {
        for url in &snapshot.url_states {
            if exact_route::canonical(url) != *url || !plan.boot(url)?.route_matches(url) {
                return Err(invalid(
                    format!("Unreachable snapshot URL {url}"),
                    "Declare a canonical URL in the routes table",
                ));
            }
            if !routes.iter().any(|(u, _)| u == url) {
                routes.push((url.clone(), format!("snapshots/{}.html", routes.len())));
            }
        }
    }
    #[cfg(test)]
    census.route_cases.clone_from(&routes);
    if options.fragment.is_none() {
        if let Some(site) = routes::split::unwitnessed(&plan, &routes)? {
            let mut diagnostic = refusal(
                diagnostic::STATIC,
                "navigationSplit belongs on the stack's root visit pane and must appear in a cold document",
                "Move the width to a pane that renders the stack's root visit",
            );
            diagnostic.range = provenance::range(map, site, &app).ok();
            return Err(diagnostic.into());
        }
    }
    let snapshot_data =
        snapshot.is_some() && plan.bindings.iter().any(|b| projection::props::dataset(&b));
    let development_view = options.development && !snapshot_data;
    let without_drawing = plan
        .facts
        .drawings
        .enabled()
        .then(|| plan::Plan::new(&compiled));
    census.mixed = routed && routes.iter().any(|(url, _)| !routes::varies(&plan, url));
    output::check_document_assets(&routes, &collected.fingerprints)?;
    let mut files = assets;
    if let Some(table) = route_table {
        files.insert("routes.json".into(), table);
    }
    if snapshot.is_some() {
        files.insert(
            "routes.json".into(),
            serde_json::to_vec(&routes.iter().cloned().collect::<BTreeMap<_, _>>()).unwrap(),
        );
    }
    finish_edit(
        comparing,
        "select routes",
        || json!({"nodes":plan.nodes.len(),"routes":routes.len()}),
    );
    let all_tabs = tab_keys::select(&plan);
    plan.facts.authored_tab_keys.clone_from(&all_tabs.authored);
    let client_shell = plan.facts.route_options.client_shell;
    // Live readers use a per-document policy. Split regions require a separate module policy.
    let can_split = !client_shell && !plan.facts.replies.enabled();
    let standalone = options.fragment.is_none() && census.embed.is_none();
    let cache_session =
        client_shell && standalone && !options.development && !plan.facts.replies.enabled();
    let full_documents =
        can_split && standalone && snapshot.is_none() && !routes::split::selected(&plan);
    let supports_regions = full_documents && !drawing::Drawings::any_surface(&plan);
    let literal_regions = supports_regions
        && routed
        && matches!(cold_entries, ColdEntries::Automatic)
        && regions::literal::admitted(&plan, &routes, census, &all_tabs);
    let request_regions = supports_regions
        && match cold_entries {
            ColdEntries::Automatic => regions::eligible(&plan) && regions::can_defer(&plan),
            ColdEntries::Full => false,
            ColdEntries::CompareDeferred => regions::eligible(&plan),
        };
    census.split_regions = !options.development && (request_regions || literal_regions);
    // SDUI's document policy excludes the blob modules used by transactional route splits.
    let uses_sdui = options.fragment.is_none() && sdui::publish::plan_uses_sdui(&plan);
    census.sdui_document = uses_sdui && census.embed.is_none();
    let tx_split = region_tx::check_eligible(
        &plan,
        options,
        census,
        snapshot.is_some(),
        literal_regions,
        request_regions,
    ) && !uses_sdui
        && can_split;
    census.tx_split = tx_split;
    let release_single_session = tx_opt::release_single_session(&plan, options, census, tx_split);
    let account = admission::auth::declared(&plan);
    census.data_regions = full_documents
        && !account
        && drawing::Drawings::can_share_data(&plan)
        && routed
        && !(options.development || census.split_regions || tx_split || census.edit_only)
        && matches!(cold_entries, ColdEntries::Automatic)
        && regions::data_split::admitted(&plan, &routes, map);
    census.shared_region_url = census.split_regions
        && request_regions
        && !census.edit_only
        && regions::share_url(shells.len(), routes.len(), plan.routes.len());
    #[cfg(test)]
    if census.publication_work.share_by_shells {
        census.shared_region_url &= shells.len() >= 8;
    }
    census.deferred_route_hrefs = if census.shared_region_url {
        url_inputs::shared_hrefs(&plan)
    } else {
        Default::default()
    };
    census.literal_regions = literal_regions;
    let baked_stack = census.split_regions && !regions::stack_views(&plan).is_empty();
    // Startup transports run before the document can fence a change of login.
    census.route_launch =
        !account && options.fragment.is_none() && census.embed.is_none() && snapshot.is_none();
    #[cfg(not(test))]
    let cache = true;
    #[cfg(test)]
    let cache = !census.publication_work.disable_activation_cache;
    census.activation_cache = cache.then(Default::default);
    census.css_sheet.init_for_build(
        &plan,
        options,
        census.embed.is_some(),
        census.edit_only,
        census.paint.is_some(),
    );
    let shared = route_documents::Shared {
        options,
        map,
        app: &app,
        routes: &routes,
        shells: &shells,
        all_tabs: &all_tabs,
        control_mode_css: &control_mode_css,
        viewport_meta: &viewport_meta,
        preview_head: &preview_head,
        app_head: &collected.head,
        fonts: &fonts,
        title,
        lang,
        pointer_local_insets,
        edit_measure,
        client_shell,
        cache_session,
        routed,
        drag,
        literal_mode,
        base_live,
        style_candidate,
        development_view,
        snapshot_data,
        tx_split,
        release_single_session,
        request_regions,
        literal_regions,
        baked_stack,
        control_paired_paint,
    };
    let mut out = route_documents::Out {
        files,
        ..Default::default()
    };
    let threads = route_documents::threads(
        &plan,
        census,
        &shared,
        readers.is_empty(),
        snapshot.is_some(),
    );
    if threads > 1 {
        route_documents::project_parallel(&shared, &plan, census, threads, &mut out)?;
    } else {
        let alone = route_documents::Alone {
            snapshot: snapshot.as_ref(),
            without_drawing: without_drawing.as_ref(),
            readers: &mut readers,
        };
        route_documents::project(&shared, &plan, census, &routes, alone, &mut out)?;
    }
    OpenStage::Assemble.report(options, census)?;
    let route_documents::Out {
        mut files,
        statuses,
        mut tabs_by_document,
        mut document_files,
        route_records,
        readonly_sites,
        control_needs,
        elements,
        region_links,
        mut activations,
        mut region_scripts,
        long_list_hints,
        tx_docs,
    } = out;
    census.css_sheet.finalize_files(
        &document_files,
        &mut files,
        &mut region_scripts,
        &mut activations,
        &mut census.boots,
    );
    if cache_session {
        output::cache_session(&mut files, &activations);
    }
    let document_statuses = head::apply_statuses(&mut files, statuses)
        .map_err(input_error("Restore the route table"))?;
    let mut import_map = chunk_api::ImportMap::default();
    let split = region_tx::TxDoc::run_splits(
        &plan,
        literal_regions,
        tx_split,
        &routes,
        &region_links,
        &region_scripts,
        &tx_docs,
        &activations,
        &all_tabs,
        &mut tabs_by_document,
        &mut document_files,
        &mut files,
        census,
        &mut import_map,
    )?;
    tx_lazy::maybe_wrap_documents(&plan, options, census, &document_files, &mut files);
    let mut tab_scripted = std::collections::BTreeSet::new();
    for file in &document_files {
        let bytes = files.get_mut(file).expect("a published document exists");
        if let Some(script) = tabs_by_document.remove(file) {
            tab_scripted.insert(file.clone());
            tab_keys::emit(bytes, options.fragment.as_deref(), script);
        }
        if options.fragment.is_none() {
            bytes.reserve_exact(output::DOCUMENT_END.len());
            bytes.extend_from_slice(output::DOCUMENT_END.as_bytes());
        }
    }
    if admission::auth::declared(&plan)
        && census.web_auth.as_ref().is_some_and(|a| a.pkce.is_some())
    {
        admission::auth::publish_client(&mut files)
            .map_err(input_error("Move the colliding route or asset"))?;
    }
    let static_route_reasons = native_route::settle_reasons(
        &plan,
        map,
        &app,
        route_records,
        &split,
        &tab_scripted,
        literal_regions,
    );
    regions::record_policies(&plan, census, &split, &files, &import_map)
        .map_err(|why| refusal(diagnostic::STATIC, why, "Restore the region boot"))?;
    if uses_sdui {
        sdui::publish::attach(&document_files, &mut files)
            .map_err(|why| refusal(diagnostic::STATIC, why, "Restore SDUI publication"))?;
    }
    if !census.edit_only && census.embed.is_none() {
        files.entry("404.html".into()).or_insert_with(|| {
            let mut page = projection::Page::default();
            page.html.push_str("<h1>Not found</h1>");
            (output::open_document("Not found", lang, &page, ("", "", ""), "", false)
                + output::DOCUMENT_END)
                .into_bytes()
        });
    }
    if census.agent_manifest && options.fragment.is_none() && !census.edit_only {
        agent_manifest::attach(&compiled, &mut files, &collected.fingerprints)?;
    }
    if options.development && !census.edit_only {
        let table = provenance::Provenance {
            version: 1,
            inputs_sha256: hash.clone(),
            elements,
        };
        files.insert(
            "provenance.json".into(),
            serde_json::to_vec(&table)
                .map_err(|e| refusal(diagnostic::IO, e.to_string(), "Rebuild the site"))?,
        );
    }
    if style_candidate && snapshot.is_none() && !base_live && !census.live_style {
        admission::admit_static(&plan, map, &app, census)?;
    }
    admission::images(&plan, map, &app, census);
    if census.refusals.is_empty() {
        census.finish(&plan, base_live || census.live_style)?;
    }
    let mut ranges = provenance::NodeRanges::new(map);
    let mut warnings = collected.warnings;
    for site in readonly_sites {
        warnings.push(control::readonly_diagnostic(ranges.range(site, &app).ok()));
    }
    warnings.extend(type_warning);
    if census.refusals.is_empty() {
        warnings.extend(motion::check_ignored(&plan, map, census));
    }
    if census.emitted_live && (options.development || routes::enabled(&plan)) {
        warnings.extend(routes::kept_values_note(&plan, map, &app));
    }
    if let Some(canonical) = delivery_canonical {
        delivery::attach_prepared(canonical, &mut files);
    }
    // Include generated sidecars and assets in the final overlap check.
    let names = files
        .keys()
        .chain(collected.fingerprints.values().map(|fp| &fp.published_path));
    let paths = &plan.facts.route_options.external_paths;
    if let Some(refusal) = output::external_collision(paths, names) {
        return Err(refusal);
    }
    OpenStage::Publish.report(options, census)?;
    let lowering_witness = Some(witness::build_witness_for_files(&compiled, &files, &hash));
    Ok(Prepared {
        regions: census.regions.clone(),
        reader_policies: if plan.facts.replies.editor || !plan.facts.replies.sites.is_empty() {
            let docs = document_files.into_iter().collect::<Vec<_>>();
            Some(
                chunk_api::reader_policies(&docs, &files, &import_map, &plan, manifest).map_err(
                    |why| refusal(diagnostic::STATIC, why, "Restore the standalone reader"),
                )?,
            )
        } else {
            None
        },
        statuses: document_statuses,
        closure: json!(census.emitted),
        control_needs,
        static_route_reasons,
        long_list_hints,
        warnings,
        layout_warnings,
        files,
        assets: collected.fingerprints,
        inputs_sha256: hash,
        receipt,
        enumerated_urls,
        app_data_wasm_sha256,
        app_source_maps,
        lowering_witness,
    })
}

#[cfg(test)]
pub(crate) mod census_tests;
#[cfg(test)]
pub(crate) mod expr_tests;
#[cfg(test)]
pub(crate) mod external_paths_tests;
#[cfg(test)]
pub(crate) mod regressions_tests;
#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
pub(crate) mod route_tests;

#[cfg(test)]
mod agent_manifest_tests;
#[cfg(test)]
mod mode_census_tests;
#[cfg(test)]
mod motion_tests;
