use crate::selection;
use crate::{artifact, ledger, root, run, run_swift, sdk_tool, strings, Failure, Result};
use exact_op::Outcome;
use exact_plan::EventKind;
use prebuilt::ResidentKind;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use swift_hooks::swift;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub simulator: bool,
    pub development: bool,
    pub reference: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Product {
    pub bundle: PathBuf,
    pub executable: PathBuf,
    pub identifier: String,
    pub executable_bytes: u64,
    pub bundle_bytes: u64,
    pub ledger: BTreeMap<String, u64>,
}

fn write_pretty(path: impl AsRef<Path>, value: &impl Serialize) -> Result<()> {
    let json = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())?;
    Ok(())
}

fn development_sites(
    map: &contract::SourceMap,
    bytes: &[u8],
    origin: Option<&origin::Origin>,
) -> Result<Vec<u8>> {
    // Opening a collection adds the slot that holds the visible rows.
    let running;
    let plan = if let Some(origin) = origin {
        running = exact_engine_origin::Collecting::running_plan(&origin.envelope)?.encode();
        &running[..]
    } else {
        bytes
    };
    Ok(map.development_table(plan, map.compiled_app_root())?)
}

pub fn prebuild(simulator: bool) -> Result<()> {
    prepare_catalogue(simulator).map(drop)
}

pub(crate) use catalogue::prepare as prepare_catalogue;
pub use catalogue::{prepare_host as prebuild_host, HostInputs};
pub use exact_apple_stamp::plist::xml_escape;
pub use session_archive::prebuild_ibex_carrier;
#[cfg(test)]
mod tier2_plan_check;
#[cfg(test)]
pub(crate) use tier2_plan_check::core_product_tier2_plan_check;

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
pub(crate) use catalogue::device_cargo;
#[cfg(target_os = "macos")]
pub use catalogue::inputs::build_environment;
pub fn prebuild_resident() -> Result<()> {
    prebuilt::prepare(|_| Ok(())).map(|_| ())
}

include!("build/archive_recipes.rs");

pub mod account_origin;
mod ahap;
pub mod appkit;
mod auth;
mod canvas;
pub mod clipboard;
pub mod delivery;
pub(crate) mod haptics;
mod motion;
pub mod native_views;
mod sdui;
mod world;
mod world_target;
pub use canvas::typecheck_caltrain_canvas_inputs;
pub use world::{check_worlds, link_swift_product, world_surface_selector};
pub use world_target::{build_target_world_archive, build_target_world_archive_with_options};
pub(crate) mod button_metrics;
mod captured_inputs;
pub use captured_inputs::{CapturedInputs, LinkSelection};
#[cfg_attr(not(unix), path = "build/catalogue_remote.rs")]
mod catalogue;
mod core_product;
pub mod mac_store;
pub use core_product::{
    build_app_core, build_app_core_from, build_app_core_seed, build_core, build_core_seed,
    build_dev_device, build_observed_pair, build_path, build_simulator_app,
    build_target_core_archive, build_target_dynamic_core_archive, build_tier2, core_archive_recipe,
    link_wall_clock, CoreArchivePlan,
};
pub mod dev_host;
pub(crate) mod images;
pub mod module_pack;
pub use images::{image_data_swift, plan_uses_image_load, uses_image_data, ImageEvents};
mod origin;
pub use origin::{admit_ios_collection, collection_declaration_range, fixed_answers};
mod list_placement;
mod origin_product;
pub use origin_product::{
    build as build_origin_product, build_probe as build_origin_probe, build_target_origin_archive,
    build_target_origin_archive_with_options, identifiers as origin_identifiers,
    origin_session_links,
};
mod app_bytecode;

pub mod actor;

mod products;
pub(crate) use products::build_preparing;
use products::{app_product, app_product_at};
pub use products::{
    build, build_app, build_app_from, build_image_field_probe, build_resident, build_resident_from,
    compile_app, compile_app_from, product_directory,
};
mod paths;
use paths::{list_fixtures, source_paths};
pub mod prebuilt;
mod publication;
mod scene_headers;
mod session_archive;
use session_archive::SessionArchive;
pub(crate) mod sharing;
mod swift_hooks;
mod swift_link;
#[cfg(test)]
use launch_link_tests::plist;
pub use paths::{build_scroll_only_automation_seed, catalogue_archive, fold_sdk_source};
pub use publication::{build_app_with_launch_audit, outcome};
use publication::{launch_link, worlds};
pub use scene_headers::scene_headers;
pub(crate) use swift_hooks::is_gesture_commit;
pub use swift_hooks::window_hooks::{emit_fold_hooks, SCROLL_EDGE_HOOKS};
pub use swift_hooks::{
    emit_image_loader_hooks, emit_row_raster_list_links, scene_catalogue, standalone_search_hooks,
    TEXT_INPUT_ALIGNMENT, TEXT_INPUT_DIRECTION, TEXT_INPUT_HINTS, TIER2_TEXT_C_HEADER,
    TRANSFORM_FRAME_VIEW_HOOK, WORKER_ENGINE_C_HEADER,
};
pub use swift_link::compile_macos_release;
pub mod resident;
pub mod seed_patches;
mod vectors;
pub mod wakelock;
const SWIFT_OPTIMIZATION: &str = "-Osize";

pub(crate) fn swift_args<'a>(
    option: &'static str,
    values: impl IntoIterator<Item = &'a str> + 'a,
) -> impl Iterator<Item = String> + 'a {
    values
        .into_iter()
        .flat_map(move |value| [option.to_owned(), value.to_owned()])
}

fn frameworks(media: bool, core_text: bool) -> impl Iterator<Item = String> {
    let names = selected([
        (true, "UIKit"),
        (true, "QuartzCore"),
        (true, "Security"),
        (media, "AVFoundation"),
        (media, "CoreMedia"),
        (core_text, "CoreText"),
    ]);
    swift_args("-framework", names)
}

fn selected<'a>(flags: impl IntoIterator<Item = (bool, &'a str)>) -> impl Iterator<Item = &'a str> {
    flags
        .into_iter()
        .filter_map(|(enabled, flag)| enabled.then_some(flag))
}

fn swift_defines<const N: usize>(flags: [(bool, &'static str); N]) -> impl Iterator<Item = String> {
    swift_args("-D", selected(flags))
}

const SWIFT_IMAGES: &[&str] = &["-Xcc", "-DIMAGES"];
const SWIFT_VECTORS: &[&str] = &["-Xcc", "-DVECTORS"];
const SWIFT_NATIVE_HINTS: &[&str] = &["-Xcc", "-DNATIVE_HINTS"];
const SWIFT_SCENE_ADMISSION: &[&str] = &["-Xcc", "-DSCENE_ADMISSION"];
const SWIFT_OBSERVATION: &[&str] = &["-D", "OBSERVATION"];
enum BuildAction<'a> {
    Compile,
    Link,
    LinkWithLaunchAudit(&'a Path),
    /// Link the product with a session archive of its own (LLP 1190 C8).
    LinkOwn(core_product::Own),
    LinkPath {
        core: bool,
        out: Option<&'a Path>,
    },
    LinkSimulatorApp,
    ModuleHost(&'a Path),
    /// Link that product again, with the host's launch mark compiled in.
    LinkObserved(core_product::Own),
    LinkOrigin,
    LinkOriginProbe(origin_product::Probe<'a>),
    #[cfg(test)]
    OriginLinkSeed {
        origin: bool,
        out: &'a Path,
        edit: &'a origin_product_tests::LinkEdit<'a>,
    },
    LinkImageFieldProbe,
    LinkScrollOnlyAutomationSeed,
    RecordSwift {
        selection: &'a mut String,
        archive: Option<&'a Path>,
    },
    PrepareAndLink(fn(bool) -> Result<PathBuf>),
}

trait SwiftFiles {
    fn swift(&mut self, enabled: bool, source: &str);
    fn group(&mut self, directory: &str, files: &[&str]);
}

impl SwiftFiles for Vec<PathBuf> {
    fn swift(&mut self, enabled: bool, source: &str) {
        if enabled {
            self.push(root().join(format!("apple/{source}.swift")));
        }
    }

    fn group(&mut self, directory: &str, files: &[&str]) {
        let base = root().join("apple").join(directory);
        self.extend(files.iter().map(|name| base.join(format!("{name}.swift"))));
    }
}

fn build_fix(platform: &str) -> [&str; 7] {
    let tool = "exact-apple-tool";
    ["cargo", "run", "-p", tool, "--", "build", platform]
}

fn build_at(
    options: Options,
    (app, source): (&str, &Path),
    transport: bool,
    unused: bool,
    resident: Option<(&str, &Path, ResidentKind)>,
    action: BuildAction<'_>,
    selected_canvas: Option<&canvas::CanvasProduct>,
) -> Result<Option<Product>> {
    let compile_only = matches!(action, BuildAction::Compile);
    let mut own = core_product::Selected::for_build(&action, options.development);
    let probe = match action {
        BuildAction::LinkOriginProbe(source) => Some(source),
        _ => None,
    };
    let qualify_origin = matches!(action, BuildAction::LinkOrigin) || probe.is_some();
    #[cfg(test)]
    let qualify_origin =
        qualify_origin || matches!(action, BuildAction::OriginLinkSeed { origin: true, .. });
    let unpublished = compile_only || options.reference;
    let app_dir = match source.parent() {
        Some(dir) if dir.as_os_str().is_empty() => Path::new("."),
        Some(dir) => dir,
        None => return Err("app source needs a parent directory".into()),
    };
    let manifest = contract::Manifest::read(app_dir).map_err(Failure::check)?;
    let manifest_id = publication::manifest_id(&action, &manifest, options)?;
    let versions = manifest_id
        .as_ref()
        .map(|_| exact_apple_stamp::plist::BundleOverrides::default().versions(&manifest))
        .transpose()
        .map_err(|error| Failure::check(error.message))?;
    let launch_link = launch_link(&manifest.json)?;
    let (app_worlds, contact_surfaces) = check_worlds(app_dir, &manifest.json)
        .map_err(|finding| Failure::Admission(vec![finding]))?;
    let default_world = app_worlds.keys().next().map_or("world", String::as_str);
    let Options {
        simulator,
        development,
        reference,
    } = options;
    let (platform, sdk_name, _) = catalogue::names(simulator);
    let flavor = if development {
        "development"
    } else {
        "release"
    };
    let mut standalone_drawers = Vec::new();
    let mut origin = None;
    let mut haptics = haptics::Patterns::default();
    let mut app_bytecode = None;
    let compiled = if reference {
        None
    } else {
        let fix = build_fix(platform);
        let target = match action {
            _ if resident.is_some() => origin::Target::Resident,
            BuildAction::ModuleHost(_)
            | BuildAction::LinkPath { core: true, .. }
            | BuildAction::LinkSimulatorApp
            | BuildAction::LinkOwn(core_product::Own::Core | core_product::Own::DynamicCore)
            | BuildAction::LinkObserved(core_product::Own::Core) => origin::Target::Core,
            _ => origin::Target::Standalone(app_dir, compile_only),
        };
        let (compiled, selected) =
            origin::compile_for_build(source, target, qualify_origin, |errors| {
                Failure::compilation_refusals(errors, &fix)
            })?;
        reject_if!(qualify_origin && selected.is_none() =>
            "origin qualification requires a collection envelope".into());

        haptics = haptics::Patterns::for_plan(app_dir, &manifest.json, &compiled.0)
            .map_err(|e| Failure::finding(e, &["exact", "check", "ios"]))?;
        origin = selected;
        manifest
            .admit_data_actor(
                resident.is_none()
                    && !own.is_shared_host()
                    && selected_canvas.is_none()
                    && app_worlds.is_empty()
                    && !selection::app_drawers_requested(&compiled.0, app_dir, compile_only),
                development,
            )
            .map_err(|why| Failure::finding(why, &fix))?;
        own.config.data_actor = manifest.data_actor().map(str::to_owned);
        let bytes = compiled.0.encode();
        if origin.as_ref().is_none_or(|o| o.account_sources) {
            app_bytecode = app_bytecode::resolve(
                app_dir,
                &compiled.0,
                &compiled.1,
                development,
                resident.is_some(),
            )
            .map_err(|why| Failure::finding(why, &fix))?;
        }
        if !compile_only && resident.is_none() {
            publication::check_extensions(&manifest.json)?;
        }
        let has_world = !app_worlds.is_empty();
        reject_if!(has_world && resident.is_some() =>
            "resident iOS sessions cannot mount declared worlds; build a standalone iOS app instead".into());
        own.set_worlds(has_world);
        // Before the kind refusals: this one names each canvas and its surface.
        if selected_canvas.is_none() && !has_world {
            standalone_drawers = selection::app_canvas(&compiled.0, app_dir, compile_only)?;
        }
        let has_canvas = selected_canvas.is_some() || !standalone_drawers.is_empty();
        if let Some((_, message)) = button_metrics::target_error(&compiled.0, &manifest) {
            return Err(Failure::finding(message, &fix));
        }
        if !has_canvas && !has_world {
            crate::recorded_canvas::check_plan(&compiled.0)
                .map_err(|error| Failure::finding(error, &fix))?;
        }
        let mut refusals = crate::admit::canvas_refusals(&compiled.0, has_canvas);
        let tier2_promotions = if resident.is_none() && !reference {
            selection::tier2_text_promotions(&compiled.0)
        } else {
            Vec::new()
        };
        if !tier2_promotions.is_empty() && !own.is_tier2() {
            let diagnostic = selection::format_tier2_promotion_diagnostic(&tier2_promotions);
            if origin.is_some() || has_canvas {
                let kind = if origin.is_some() { "origin" } else { "Canvas" };
                refusals.push(format!(
                    "{diagnostic} ({kind} products do not link Tier-2 text archives yet)"
                ));
            } else if own.promote_tier2() {
                eprintln!("exact-apple-tool: {diagnostic}");
            }
        }
        let styles = selection::style_refusals_for_product(&compiled.0, own.is_tier2(), has_canvas);
        if !styles.is_empty() {
            let names: Vec<_> = styles
                .iter()
                .map(|(node, name)| format!("{name} on plan node {node}"))
                .collect();
            refusals.push(format!(
                "{}; remove those styles or add their scene and applier translation",
                names.join(", ")
            ));
        }
        let check = ["exact", "check", "ios", &source.to_string_lossy()];
        (own.config.bar_menus, own.packages) = crate::admit::check_product(
            &compiled, app_dir, has_canvas, has_world, refusals, &check,
        )?;
        if origin.as_ref().is_some_and(|o| o.account_files) {
            own.account_files = true;
            own.packages = Default::default();
        }
        own.configure_plan_providers(
            &compiled.0,
            &manifest.json,
            (has_canvas, resident.is_some(), origin.is_some()),
        )
        .map_err(|message| Failure::finding(message.to_string(), &fix))?;
        if resident.is_none() {
            let mut gaps = Vec::new();
            if let Err(reason) =
                origin::admit_engine_with_sites(&compiled.0, origin.as_ref(), &mut gaps)
            {
                let failure = crate::admit::paint_failure(&compiled.0, &compiled.1, &gaps, &reason);
                return Err(failure.unwrap_or_else(|| {
                    Failure::finding(format!("iOS core engine cannot admit plan: {reason}"), &fix)
                }));
            }
        }
        let vector_data = (!has_canvas
            && (resident.is_some() || exact_apple_stamp::vectors::needed(&compiled.0)))
        .then(|| exact_apple_stamp::vectors::bake(&compiled.0))
        .transpose()?;
        Some((compiled, bytes, vector_data))
    };
    // Account apps dispatch through the door. Their view is never a Session pointer.
    let ibex_carrier = origin.is_none() && app_bytecode.is_some();
    let (dedicated, session_archive) = own.select_session_archive(
        compiled.as_ref().map(|((plan, _), _, _)| plan),
        origin.is_some() || resident.is_some() || !standalone_drawers.is_empty(),
        ibex_carrier,
        development.then_some(app_dir),
    );
    let archive_root = if unpublished || dedicated || session_archive.is_some() {
        root().join("target/skelios")
    } else if let BuildAction::PrepareAndLink(prebuild) = action {
        prebuild(simulator)?
    } else {
        catalogue::read(simulator)?
    };
    let app = if reference { "reference" } else { app };
    // The installed host has no simulator probe or its external clock object.
    let simulator_checks = simulator && !own.module_host;
    let observed = simulator_checks || own.observed;
    let engine = if origin.is_some() {
        "-origin"
    } else {
        own.suffix()
    };
    let name = probe.map_or_else(
        || format!("{platform}-{app}{engine}-{flavor}"),
        |probe| format!("{platform}-{app}{engine}-{flavor}-probe-{}", probe.name),
    );
    let matrix = compile_only.then(|| product_directory("compile-only"));
    let out = resident
        .map(|(_, out, _)| out.to_path_buf())
        .or_else(|| matrix.as_ref().map(|root| root.join(&name)))
        .or_else(|| match action {
            BuildAction::LinkPath { out, .. } => out.map(Path::to_owned),
            _ => None,
        })
        .unwrap_or_else(|| product_directory(&name));
    #[cfg(test)]
    let out = match &action {
        BuildAction::OriginLinkSeed { out, .. } => out.to_path_buf(),
        _ => out,
    };
    let simulator_dev = simulator && development && !compile_only && resident.is_none();
    // A resident already owns its directory. Keep the generated include,
    // archive and bundle together until the release record is published.
    let output = resident
        .is_none()
        .then(|| publication::Output::claim(&out))
        .transpose()?;
    let (mut cache, mut jobs) = (matrix, None);
    let shared_host = resident.is_some() || reference || own.is_shared_host();
    let (names, bundle, executable, stage) = publication::ProductNames::prepare(
        &out,
        &manifest,
        shared_host,
        output.as_ref().filter(|_| simulator_dev),
    )?;
    let app_target = (resident.is_none() && !reference).then_some(&manifest);
    let (triple, minimum_os) = swift_link::deployment_target(simulator, app_target)?;
    let sdk = sdk_tool("xcrun", &strings(&["--sdk", sdk_name, "--show-sdk-path"]))?;
    let identifier = publication::identifier(
        manifest_id,
        (app, engine, flavor),
        resident.map(|(id, _, _)| id),
        probe.map(|p| p.name),
    );
    let is_resident = resident.is_some();
    let mut flags = swift_link::SwiftFlags {
        scene_admission: is_resident,
        landmarks: is_resident,
        nav_chrome: is_resident,
        ..Default::default()
    };
    let (mut delivery_json, mut auth) = (None, None);
    let dynamic_core = own.is_dynamic_core();
    let mut typography = is_resident || dynamic_core;
    let mut catalogue = String::new();
    let mut piece = "session";
    let mut selected_inputs = None;
    let mut native_hints = is_resident || !standalone_drawers.is_empty();
    let mut keyboard_host = false;
    let standalone_canvas = if standalone_drawers.is_empty() {
        None
    } else {
        let ((plan, _), _, _) = compiled.as_ref().expect("Canvas plan");
        Some(canvas::prepare(
            app_dir,
            &out,
            options,
            standalone_drawers,
            canvas::Host::Standalone { ibex_carrier },
            false,
            plan,
        )?)
    };
    let canvas_product = selected_canvas.or(standalone_canvas.as_ref());
    let canvas = canvas_product.is_some();
    let canvas_config = canvas_product.map(|product| product.configuration);
    let canvas_images = canvas_config.is_some_and(|config| config.images);
    let canvas_field_events = canvas_config.is_some_and(|config| config.field_events);
    if let Some(canvas) = canvas_product {
        fs::write(
            bundle.join("canvas-drawers.json"),
            serde_json::to_vec(&canvas.drawers).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
    }
    let mut sources = vec![root().join("apple/swift/App.swift")];
    let mut launch_marks = false;
    let mut multiple_scenes = false;
    let audit_launch = match action {
        BuildAction::LinkWithLaunchAudit(source) => Some(source),
        _ => None,
    };
    let hooks = if let Some(((plan, map), bytes, vector_data)) = compiled {
        let vectors = vector_data.is_some();
        let vector_acceptance = vectors && development && app.starts_with("apple-vectors");
        if let Some(bytes) = vector_data {
            fs::write(bundle.join("vectors.bin"), bytes).map_err(|e| e.to_string())?;
            sources.push(root().join("apple/vectors/Host.swift"));
            sources.swift(vector_acceptance, "tool/tests/vectors/Checks");
        }
        let images = canvas_images || !canvas && (is_resident || selection::native(&plan, "Image"));
        let mut hooks = swift_link::select_opt_in_hosts(
            &plan,
            app_dir,
            canvas,
            is_resident,
            dynamic_core,
            &mut sources,
            &own,
        )?;
        hooks.appearance_acceptance = (development || simulator) && app == "apple-appearance";
        let accessibility_fixture =
            matches!(app, "product-tabs" | "hidden-row-access" | "inline-access");
        hooks.notes_acceptance = development && app == "notes" && !is_resident;
        hooks.captured_input_acceptance = simulator
            && matches!(
                app,
                "apple-list-captured-inputs" | "apple-image-captured-inputs"
            )
            && !is_resident;
        hooks.list_acceptance = (app == "apple-list-captured-inputs"
            || (development || simulator) && matches!(app, "apple-list" | "apple-list-loopback"))
            && !is_resident;
        hooks.navigation_acceptance = simulator
            && (matches!(app, "apple-navigation" | "navigation-inset-work")
                || app.starts_with("navigation-late-scroll-"));
        hooks.scene_admission_acceptance = simulator && app == "scene-admission";
        hooks.nested_paging_fixture = simulator
            && matches!(
                app,
                "nested-paging" | "nested-paging-direct" | "nested-paging-placements"
            );
        hooks.nav_pop_acceptance =
            simulator && (app == "phase-urls" || app.starts_with("phase-urls-"));
        hooks.native_callback_acceptance =
            simulator && (app == "native-callbacks" || app.starts_with("native-callbacks-"));
        hooks.tabs_acceptance = development && app == "apple-tabs";
        hooks.alerts_acceptance = (development || simulator) && app == "apple-alerts";
        hooks.sdui = selection::sdui(&plan);
        own.config.file_picker = hooks.file_picker;
        own.config.bound_path = plan
            .nodes
            .iter()
            .enumerate()
            .any(|(i, _)| exact_vector::lower::has_bound_path(&plan, i as u32));
        own.config.date_picker = hooks.date_picker.any();
        flags.image_control_hit = images && (is_resident || selection::image_control_hit(&plan));
        let reloadable = is_resident || dynamic_core;
        let enabled = |test: fn(&exact_plan::Plan) -> bool| reloadable || test(&plan);
        let image_events = images::ImageEvents::select(&plan, images, is_resident && !canvas);
        hooks.accessibility = enabled(selection::accessibility);
        hooks.test_identifiers = enabled(selection::test_identifiers);
        hooks.visual_effects = is_resident || selection::visual_effects(&plan);
        hooks.snap = is_resident || selection::snap(&plan);
        sources.swift(hooks.visual_effects, "swift/NativeAppearance");
        sources.swift(hooks.snap, "swift/Snap");
        sources.swift(hooks.appearance_acceptance, "tool/tests/appearance/Checks");
        hooks.document_head = is_resident || selection::native(&plan, "Head");
        flags.landmarks |= selection::landmarks(&plan);
        hooks.colour_scopes = is_resident || selection::colour_scopes(&plan);
        let scheme = exact_core_link::plan_uses_set_scheme(&plan);
        flags.scene_admission =
            canvas || hooks.document_head || flags.landmarks || hooks.colour_scopes || scheme;
        sources.swift(hooks.colour_scopes, "swift/ColourScopes");
        sources.swift(hooks.document_head, "swift/Head");
        hooks.hrefs = is_resident || selection::hrefs(&plan);
        let mut owner = swift_hooks::owner_policy(&plan);
        let fold_env = owner.select_geometry(&plan, is_resident, dynamic_core, canvas);
        owner.scroll_drag_start |= reloadable && !canvas && origin.is_none();
        owner.element_scroll = (owner.element_scroll || reloadable) && !canvas && origin.is_none();
        hooks.viewport =
            is_resident || selection::viewport(&plan) || fold_env || owner.scroll_geometry;
        let search = enabled(selection::header_search);
        own.config.bar_menus |= reloadable;
        own.config.arrangement = owner.arrangement || owner.route_bar;
        flags.nav_chrome |= (own.config.bar_menus && plan.router.is_some())
            || owner.route_bar
            || search
            || selection::navigation_chrome(&plan)
            || hooks.native_tab_bar
            || (owner.enabled && owner.routed);
        sources.swift(hooks.hrefs, "swift/Href");
        sources.swift(hooks.viewport, "swift/Viewport");
        if fold_env {
            sources.push(root().join("apple/swift/FoldHost.swift"));
            sources.swift(
                selection::viewport_preferences(&plan),
                "swift/ViewportPreferences",
            );
            sources.push(fold_sdk_source(&sdk)?);
        }
        sources.swift(flags.nav_chrome, "swift/Chrome");
        sources.swift(hooks.tabs_acceptance, "tool/tests/navigation/Tabs");
        if hooks.navigation_acceptance {
            sources.group("tool/tests/navigation", &["Checks", "LateScroll"]);
        }
        let account_images = origin.as_ref().is_some_and(|o| o.account_images);
        let account = origin.as_ref().is_some_and(|o| o.account.is_some());
        let companion = !canvas && !own.is_core() && !account && (images || vectors);
        let dialogs =
            captured_inputs::DialogEntries::for_plan(&plan, canvas, is_resident, companion);
        (flags.dialog_commands, flags.back_guards) =
            dialogs.map_or((false, false), |dialog| (dialog.commands, dialog.guards));
        hooks.alerts = is_resident || flags.dialog_commands || selection::alerts(&plan);
        hooks.accessibility |= hooks.alerts;
        let commands = sharing::select(&plan, canvas, origin.is_some(), reloadable)
            .map_err(|(_, message)| Failure::check(message))?;
        hooks.field = commands.field;
        keyboard_host = hooks.field || fold_env || hooks.native_views;
        hooks.padded_fields = hooks.field && enabled(selection::field_insets);
        let textarea = hooks.field && enabled(selection::textarea);
        hooks.growing_textarea = textarea && enabled(selection::growing_textarea);
        hooks.textarea_selection = textarea && enabled(selection::textarea_selection);
        own.config.selection_events = hooks.textarea_selection;
        flags.field_policy = enabled(selection::field_policy);
        let resident_submit = is_resident && !canvas;
        let field_submit = resident_submit
            || canvas_config.map_or_else(
                || selection::field_submit(&plan),
                |canvas| canvas.field_submit,
            );
        if let Some(canvas) = canvas_config {
            flags.accessibility_hidden = canvas.accessibility_hidden;
            flags.status_announcements = canvas.status_announcements;
            flags.authored_inert = canvas.authored_inert;
            flags.prompt_fields = canvas.prompt_fields;
            flags.field_change = canvas.field_change;
            hooks.field_keys = canvas.field_keys;
            hooks.hover = canvas.hover;
        } else {
            flags.accessibility_hidden = dynamic_core || selection::accessibility_hidden(&plan);
            flags.status_announcements = selection::status_announcements(&plan);
            flags.authored_inert = prebuilt::authored_inert(&plan);
            flags.prompt_fields = hooks.alerts && hooks.field && selection::prompt_fields(&plan);
            flags.field_change = is_resident || selection::field_handles(&plan, EventKind::Change);
            hooks.field_keys = is_resident || selection::window_keys(&plan);
            hooks.hover = is_resident || selection::listens(&plan, EventKind::Hover);
        }
        flags.field_input =
            reloadable || flags.field_change || selection::field_handles(&plan, EventKind::Input);
        let gestures = swift_hooks::needs_gesture_bridge(&plan);
        own.config.gestures = gestures;
        let layout_pan = swift_hooks::LayoutPan::for_plan(&plan);
        let gesture_commits = swift_hooks::plan_uses_gesture_commits(&plan);
        let separator_keys = resident_submit || selection::separator_keys(&plan);
        sources.swift(separator_keys, "swift/Separator");
        let keys = hooks.field_keys || separator_keys;
        let media = hooks.video || own.config.audio;
        let input_controls =
            hooks.slider || hooks.switch_control || hooks.file_picker || hooks.date_picker.any();
        let native_interactions = hooks.alerts
            || hooks.hrefs
            || keys
            || hooks.hover
            || gesture_commits
            || search
            || hooks.refresh;
        captured_inputs::add_event_sources(
            &mut sources,
            &plan,
            hooks.field && origin.is_none(),
            reloadable || canvas_field_events,
            native_interactions
                || hooks.textarea_selection
                || hooks.growing_textarea
                || canvas_field_events
                || hooks.native_views
                || image_events.any()
                || input_controls,
        );
        let markdown = swift_hooks::markdown_source(&plan, textarea, reloadable);
        let main_thread_host = flags.scene_admission
            || hooks.alerts
            || hooks.visual_effects
            || hooks.snap
            || flags.nav_chrome
            || hooks.hrefs
            || hooks.viewport
            || flags.field_policy
            || hooks.hover
            || gestures
            || media
            || hooks.select_control
            || input_controls
            || hooks.box_shadow
            || hooks.scroll_edge
            || hooks.refresh
            || hooks.motion
            || hooks.native_tab_bar
            || image_events.any();
        native_hints |= main_thread_host
            || selection::native_hints(&plan)
            || markdown
            || reloadable
            || exact_core_link::plan_uses_button_face(&plan)
            || hooks.padded_fields
            || hooks.native_views
            || hooks.hatches
            || hooks.material
            || hooks.transform;
        if hooks.alerts {
            sources.push(root().join("apple/swift/Dialogs.swift"));
            hooks.dialog_access_fixture = simulator_checks && products::is_dialog_fixture(source);
        }
        sources.swift(hooks.alerts_acceptance, "tool/tests/alerts/Checks");
        let paragraphs = enabled(selection::inline_paragraphs);
        typography |= paragraphs
            || selection::typography(&plan)
            || native_hints
            || (own.is_core() && images)
            || account_images;
        let every_row = is_resident || (canvas && hooks.alerts && flags.authored_inert);
        let ((mut header, mut registry), router) = if let Some(origin) = &origin {
            selection::swift_origin_registry(&origin.envelope)?
        } else {
            let lists = is_resident || selection::reports(&plan);
            prebuilt::registry(every_row, lists, &bytes)?
        };
        let navigation = router || dynamic_core;
        sources.swift(owner.samples_bands(), "swift/SessionChain");
        if owner.reports_owners() && navigation {
            sources.push(root().join("apple/swift/ContentOwners.swift"));
            sources.swift(owner.bar_width, "swift/AdjacentBar");
            sources.swift(
                owner.sidebar && paths::sdk_version(&sdk)? >= (27, 0),
                "swift/TabSidebar",
            );
        }
        let mut delivery_header = String::new();
        delivery_json =
            delivery::prepare(app_dir, &mut delivery_header, &mut sources, &own.packages)?;
        own.config.delivery_check = delivery_json.is_some();
        if let Some((_, message)) = delivery::check_ios(&plan, || Ok(own.config.delivery_check)) {
            return Err(message.into());
        }
        multiple_scenes = publication::supports_multiple_scenes(&plan);
        let appearance = canvas
            || hooks.hatches
            || dynamic_core
            || hooks.colour_scopes
            || hooks.hover
            || hooks.material
            || hooks.box_shadow
            || hooks.transform
            || hooks.motion
            || hooks.native_tab_bar
            || selection::appearance(&plan);
        let plan_paints = selection::emits_paint(&plan);
        flags.box_paint = plan_paints || reloadable || hooks.notes_acceptance;
        flags.routed_paint = navigation && (reloadable || plan_paints);
        typography |= canvas;
        let text_styles = hooks.field || typography || selection::text_styles(&plan);
        hooks.inline_controls =
            swift_link::text_sources(&mut sources, text_styles, typography, &plan, reloadable);
        let request_catalogue = is_resident || {
            let links = selection::required_links(&bytes)?;
            links.requests.is_some() || links.transport.is_some()
        };
        let reports = enabled(selection::reports);
        let scroll = reloadable || selection::native(&plan, "Scroll");
        if let Some(origin) = &origin {
            origin.check_view(text_styles, scroll || reports)?;
        }
        let clock = enabled(selection::clock);
        selected_inputs = if canvas {
            None
        } else if reloadable {
            Some(captured_inputs::CapturedInputs {
                clock: true,
                shown: true,
            })
        } else {
            captured_inputs::CapturedInputs::for_plan(
                &plan,
                clock,
                scroll || reports,
                companion,
                hooks.needs_shown_input(dialogs.is_some()),
            )
        };
        // Swift must pass a registry to every general archive, including a literal
        // whose manifest selects captured inputs. Resolve the archive before emitting it.
        catalogue = swift_hooks::scene_catalogue(
            vectors,
            flags.scene_admission,
            native_hints,
            typography,
            images,
        );
        piece = if companion && !is_resident && reports {
            "image_reports"
        } else if vectors && clock && !own.is_core() {
            "vectors"
        } else if companion {
            swift(clock, "images", "images_shown")
        } else if selected_inputs.is_some() {
            if !clock {
                "shown"
            } else if typography && !native_hints && !(own.is_core() || own.is_dynamic_core()) {
                "images"
            } else {
                "inputs"
            }
        } else if request_catalogue {
            "transport"
        } else if !dedicated && session_archive.is_none() && catalogue == "rust" {
            own.base_session(&plan)
        } else {
            "session"
        };
        own.register(
            &plan,
            Some(&map),
            navigation,
            images,
            native_hints,
            flags.scene_admission,
            &mut header,
            &mut registry,
        )?;
        swift_hooks::link_markdown(markdown, &mut sources, &mut header);
        if paragraphs {
            registry += include_str!("../../swift/InlineParagraph.swift");
        }
        swift_link::select_system_bars(&mut sources, &plan, reloadable && native_hints);
        hooks = swift_hooks::SwiftHooks {
            owner,
            text_styles,
            native_hints,
            row_recycle: reports,
            clock,
            worlds: !app_worlds.is_empty(),
            resident: is_resident,
            development,
            ibex_carrier,
            gestures,
            layout_pan,
            gesture_commits,
            account_view: account,
            tier2_text: own.is_tier2(),
            ..hooks
        };
        hooks.configure_window_hosts(
            &plan,
            navigation,
            navigation
                && canvas_product.is_none()
                && origin.is_none()
                && (selected_inputs.is_none() || own.is_core()),
            text_styles,
            development,
            dynamic_core,
        );
        let worker_engine = hooks.worker_engine_enabled(
            app_dir,
            own.is_core(),
            own.config.button_metrics,
            simulator,
        ) && !is_resident
            && origin.is_none()
            && !main_thread_host
            && !owner.element_scroll
            && !canvas
            && !companion
            && !own.packages.selected()
            && !own.config.wakelock
            && !own.config.orientationlock
            && !commands.share
            && !commands.open_url
            && (!hooks.material || own.config.button_metrics)
            && !selection::native_hints(&plan)
            && !selection::requires_label_breaks(&plan)
            && dialogs.is_none()
            && selected_inputs.is_some();
        let dialog_sheet = hooks.alerts
            && !canvas
            && origin.is_none()
            && !worker_engine
            && enabled(selection::dialog_sheet);
        sources.swift(dialog_sheet, "swift/DialogOwner");
        own.config.sheet_return =
            dialog_sheet && enabled(|p| selection::has_node(p, exact_schema::NodeType::List));
        if own.config.sheet_return {
            header += "void *exact_clock_shown_list_anchor(void *, const ExactSceneTarget *);\n\
                       void exact_clock_shown_release_anchor(void *);\n\
                       bool exact_clock_shown_resolve_anchor(void *, const void *, ExactSceneTarget *, double *);\n";
            registry += include_str!("../../swift/SheetReturn.swift");
        }
        if dialog_sheet || (owner.reports_owners() && navigation) {
            sources.push(root().join("apple/swift/ControllerSample.swift"));
            sources.swift(owner.samples_bands(), "swift/NativeChain");
        }
        if worker_engine {
            header += swift_hooks::WORKER_ENGINE_C_HEADER;
            sources.push(root().join("apple/worker/CoreTextMeasure.swift"));
        }
        if own.config.button_metrics {
            button_metrics::emit(
                &plan,
                worker_engine,
                &mut sources,
                &mut header,
                &mut registry,
            );
        }
        own.emit_wall_clock(session_archive, worker_engine, &mut header, &mut registry);
        own.emit_image_sizes(
            images,
            selected_inputs,
            worker_engine,
            &mut header,
            &mut registry,
        );
        let captured_inputs = selected_inputs.filter(|_| origin.is_none());
        let captured = captured_inputs.is_some();
        let placement = list_placement::select(&plan, captured, is_resident, &mut sources)?;
        if let Some(selected) = captured_inputs {
            if !app_worlds.is_empty() {
                selected.emit_worlds(&mut header, &mut registry);
            }
            selected.emit(
                &mut header,
                &mut registry,
                captured_inputs::LinkSelection {
                    native: native_hints && !worker_engine,
                    reports,
                    development,
                    inspect: simulator,
                    companion,
                    accessible: hooks.accessibility,
                    navigation,
                    live_routes: hooks.live_routes(),
                    dialog_sheet,
                    core_in_app: navigation && own.is_core(),
                    styled: text_styles,
                    worker: worker_engine,
                },
            );
            if placement {
                list_placement::emit(selected, companion, &mut header, &mut registry);
            }
        }
        sources.swift(
            flags.authored_inert && !hooks.accessibility,
            "swift/Accessibility",
        );
        if hooks.test_identifiers {
            if origin.is_some() {
                origin_product::identifiers(&mut header, &mut registry);
            } else if let Some(selected) = selected_inputs {
                selected.emit_identifiers(&mut header, &mut registry, worker_engine);
            }
        }
        let mut create = match (is_resident, selected_inputs, text_styles) {
            (true, _, true) => "exact_host_styled_session".to_owned(),
            (true, _, false) => "exact_host_session".to_owned(),
            (false, Some(_), _) => {
                let prefix = CapturedInputs::publisher(companion);
                let style = if text_styles { "_styled" } else { "" };
                let scroll = if scroll || reports { "_inputs" } else { "" };
                format!("{prefix}create{style}{scroll}")
            }
            (false, None, true) => "exact_session_create_styled".to_owned(),
            (false, None, false) => "exact_session_create".to_owned(),
        };
        if account && native_interactions {
            header.push_str("bool exact_account_view_native(void *, const ExactSceneTarget *, uint32_t, uint64_t, const uint8_t *, size_t);\nbool exact_account_view_native_decision(void *, ExactSceneNativeDecision *);\n");
            registry.push_str("let exact_session_native = exact_account_view_native\nlet exact_session_native_decision = exact_account_view_native_decision\n");
        }
        if let Some(mut dialogs) = dialogs {
            if let Some(origin) = &origin {
                dialogs.prefix = origin.view_prefix();
            }
            dialogs.emit(&mut create, &mut header, &mut registry);
        }
        sources.swift(
            hooks.captured_input_acceptance,
            "tool/tests/list/CapturedChecks",
        );
        if hooks.list_acceptance {
            sources.push(root().join("apple/tool/tests/list/ListChecks.swift"));
            fs::write(bundle.join("fixtures.json"), list_fixtures(app_dir)?)
                .map_err(|e| e.to_string())?;
        }
        hooks.image_acceptance =
            images && development && matches!(app, "apple-images" | "apple-image-mount");
        sources.swift(hooks.image_acceptance, "tool/tests/images/ProductChecks");
        if account_images {
            header += "bool exact_account_view_image_sizes(void *, const ExactSceneNaturalImageSize *, size_t, const uint8_t *, size_t);\n";
            registry += core_product::CORE_IMAGE_SHIMS;
            registry += "let exact_images_sizes = exact_account_view_image_sizes\n";
        }
        if companion {
            let (image_header, image_swift) = images::image_api(flags.scene_admission)?;
            header += &image_header;
            registry += &image_swift;
        }
        if images {
            images::attach_sources(&mut sources, image_events.any());
        }
        if !is_resident && captured && !worker_engine {
            let measure_type = swift(text_styles, "ExactStyledMeasure", "ExactMeasure");
            header += &format!(
                "void *{create}(const uint8_t *, size_t, uint64_t, float, float, float, {measure_type}, void *);\n"
            );
        }
        let measure = swift(text_styles, "measureStyledText", "measureText");
        match canvas_config {
            Some(canvas) => canvas.emit_clock(&mut header, &mut registry),
            None if origin.is_some() => {
                origin_product::startup(
                    &mut header,
                    &mut registry,
                    &mut sources,
                    simulator,
                    clock,
                    probe,
                    origin.as_ref().and_then(|origin| origin.account.as_deref()),
                );
            }
            None if worker_engine => {
                registry += "func createAppSession(_ b: UnsafePointer<UInt8>?, _ n: Int, _ id: UInt64, _ w: Float, _ h: Float, _ font: Float, _ openAtCreation: Bool = true) -> UnsafeMutableRawPointer? { ";
                if own.config.grouped_rows {
                    registry += "_ = groupedSeparatorEnd; ";
                }
                registry += "return exact_worker_create_styled_ctx_inputs(b, n, id, w, h, font, createWorkerCoreTextContext, dropWorkerCoreTextContext, measureWorkerCoreText, appLinks(openAtCreation)) }\n";
            }
            None => registry += &swift_hooks::create_app_session(&create, measure, is_resident),
        }
        hooks.heading = navigation || selection::heading(&plan);
        let has_buttons = hooks.button || selection::native(&plan, "Pressable");
        hooks.scroll_touch = scroll && (has_buttons || hooks.hrefs || hooks.inline_controls);
        if has_buttons && !hooks.accessibility {
            registry += "@inline(__always) func hasButtonCaptions(_: Snapshot) -> Bool { true }\n";
        }
        if reports {
            sources.group("swift", &["Reports", "RowRecycle"]);
        }
        sources.swift(clock, "swift/Wake");
        sources.swift(
            hooks.button
                || hooks.field
                || hooks.select_control
                || hooks.colour_scopes
                || hooks.hrefs
                || hooks.window_tint,
            "swift/Control",
        );
        sources.swift(hooks.button, "swift/ButtonCaption");
        sources.swift(hooks.button, "swift/Button");
        sharing::emit(
            selected_inputs,
            sharing::Commands {
                origin: origin
                    .as_ref()
                    .filter(|_| account)
                    .map(origin::Origin::view_prefix),
                companion,
                reveal: owner.element_scroll,
                scheme: (scheme || reloadable) && !canvas && origin.is_none(),
                ..commands
            },
            &mut sources,
            &mut header,
            &mut registry,
        );
        if hooks.field {
            captured_inputs::emit_field_entries(
                &mut sources,
                &mut header,
                &mut registry,
                captured_inputs::FieldEntries {
                    origin: origin.as_ref().map(origin::Origin::view_prefix),
                    canvas,
                    selected: selected_inputs,
                    companion,
                    submit: field_submit,
                    completion: selection::field_completion(&plan),
                    image_queue_probe: simulator
                        && matches!(action, BuildAction::LinkImageFieldProbe),
                    commands: commands.field_drain,
                    autofocus: enabled(selection::autofocus),
                    secure: canvas_config.map_or_else(
                        || is_resident || selection::secure_field_text(&plan),
                        |product| product.secure_field,
                    ),
                    shown: captured_inputs.is_some_and(|s| s.shown) || canvas_field_events,
                },
            );
        }
        captured_inputs::emit_installers(
            &mut header,
            &mut registry,
            canvas,
            resident_submit,
            [
                flags.field_policy,
                field_submit,
                keys,
                hooks.hover,
                gesture_commits && !account,
            ],
        );
        hooks.fields_acceptance = development && app == "apple-fields";
        sources.swift(hooks.field_keys, "swift/FieldKeys");
        sources.swift(hooks.hover, "swift/Hover");
        sources.swift(hooks.fields_acceptance, "tool/tests/fields/Checks");
        sources.swift(hooks.scroll_touch, "swift/ScrollTouch");
        sources.swift(hooks.scroll_touch && hooks.button, "swift/ScrollButton");
        sources.swift(appearance, "swift/Style");
        sources.swift(hooks.heading, "swift/Heading");
        hooks.accessibility_acceptance =
            hooks.accessibility && development && (accessibility_fixture || is_resident && !canvas);
        if hooks.accessibility {
            let accessibility = swift(
                images,
                exact_scene_images::ACCESSIBILITY_SWIFT,
                exact_scene::ACCESSIBILITY_SWIFT,
            );
            let file = out.join("SceneAccessibility.swift");
            fs::write(&file, accessibility).map_err(|e| e.to_string())?;
            sources.push(file);
            sources.push(root().join("apple/swift/Accessibility.swift"));
            if hooks.accessibility_acceptance {
                sources.group("tool/tests/accessibility", &["Checks", "Reference", "Tree"]);
            }
        }
        hooks.image_accessibility_acceptance =
            simulator && images && hooks.accessibility && !canvas;
        sources.swift(
            hooks.image_accessibility_acceptance,
            "tool/tests/images/MixedChecks",
        );
        sources.swift(
            gestures || layout_pan != swift_hooks::LayoutPan::None || flags.back_guards,
            "swift/GestureScroll",
        );
        hooks.attach_optional_bridges(app_dir, simulator, &mut header, &mut sources);
        own.config.ibex_carrier = ibex_carrier;
        header += &delivery_header;
        own.select_plan_updates(own.config.delivery_check || is_resident);
        auth = auth::prepare(&manifest, &mut header, &mut sources)?;
        sources.swift(hooks.test_identifiers, "swift/TestIdentifiers");
        let ordinary_resident = resident.is_some_and(|(_, _, kind)| !kind.draws());
        hooks = swift_hooks::SwiftHooks {
            appearance,
            typography,
            button_face: native_hints,
            field_input: flags.field_input || resident.is_some_and(|(_, _, kind)| kind.draws()),
            textarea,
            markdown,
            vectors,
            spring_links: is_resident || selection::spring_links(&plan),
            drag_links: is_resident || selection::drag_links(&plan),
            local_drops: is_resident || selection::local_drops(&plan),
            images,
            image_companion: companion,
            image_data: images && (reloadable || uses_image_data(&plan)),
            image_edges: images && (reloadable || images::uses_edges(&plan)),
            symbol_paint: images && (reloadable || images::uses_symbol_paint(&plan)),
            image_events,
            audio: own.config.audio,
            app_modules: own.packages.calls,
            background_calls: own.packages.background_calls,
            scene_content: navigation || hooks.alerts,
            scroll_only_automation_seed: matches!(
                action,
                BuildAction::LinkScrollOnlyAutomationSeed
            ),
            worker_engine,
            scroll,
            fold_env,
            captured_shown: ordinary_resident || captured_inputs.is_some_and(|s| s.shown),
            captured_clock: ordinary_resident
                || canvas_config.is_some_and(|c| c.clock)
                || captured_inputs.is_some_and(|s| s.clock),
            canvas,
            world_selector: world_surface_selector(&plan, default_world),
            contact_surfaces: contact_surfaces.clone(),
            canvas_field_events,
            observation: simulator_checks || hooks.notes_acceptance,
            simulator_nav_walk: simulator_checks && navigation && !is_resident,
            vector_acceptance,
            canvas_acceptance: canvas_product.is_some_and(|product| simulator && product.fixture),
            tier2_stress_lab: own.has_tier2_stress_lab(),
            delivery: delivery::hooks(&delivery_json, &origin, probe),
            auth: auth.as_deref().map(auth::hooks),
            ..hooks
        };
        hooks.prepare_background(&identifier, &manifest, &plan, app_bytecode.as_deref())?;
        hooks.select_editors(search && origin.is_none(), keyboard_host, &mut sources);
        hooks.select_chrome_extras(flags.nav_chrome, &plan, reloadable, &mut sources);
        hooks.select_menus(
            &mut registry,
            &mut sources,
            flags.nav_chrome,
            own.config.bar_menus && hooks.alerts,
            hooks.hrefs
                && (is_resident
                    || dynamic_core
                    || selection::native_property(&plan, &[exact_schema::PropId::ContextPopover])),
            images,
        );
        hooks.select_list_paint(&plan, dynamic_core || ordinary_resident, &mut sources);
        if own.packages.push_notifications() {
            let environment = swift(simulator || development, "sandbox", "production");
            registry += &format!("let exactPushEnvironment = {environment:?}\n");
            sources.push(root().join("modules/packages/notifications/swift/PushDelegate.swift"));
        }
        hooks.emit(&mut registry);
        let haptic_commands = own.select_haptic_commands(&plan, &hooks);
        let prefix = haptics::action_prefix(origin.as_ref(), selected_inputs, worker_engine);
        if own.config.delivery_check {
            delivery::link_checks(prefix, &mut header, &mut registry);
        }
        hooks.select_foreground_blur(&plan, reloadable, &mut registry, &mut sources);
        if own.config.clipboard_writer {
            clipboard::link(prefix, &mut header, &mut registry, &mut sources);
        }
        own.link_screen_requests(prefix, &mut header, &mut registry, &mut sources)?;
        let press_feedback = haptics::link_press(&plan, reloadable, &mut registry, &mut sources);
        haptics.link(
            haptic_commands.then_some(prefix),
            press_feedback || gestures || !app_worlds.is_empty(),
            &mut header,
            &mut registry,
            &mut sources,
        );
        let transport = account_origin::transport(transport, origin.as_ref());
        let launch_transport =
            transport && !is_resident && (dynamic_core || !plan.fetches.is_empty());
        launch_marks = development && launch_transport;
        registry += &swift_hooks::launch_hooks(
            launch_marks,
            audit_launch.is_some(),
            launch_transport,
            origin.as_ref().is_some_and(|o| o.account.is_none()) && simulator_checks,
            simulator_checks,
        );
        if let Some(target) = app_target {
            if let Some(entry) = crate::admit::fresh_entry(&plan, &target.json)? {
                registry += &format!(
                    "func freshWindowLocation(_: ScreenController) -> String {{ {entry:?} }}\n"
                );
            }
        }
        fs::write(out.join("Links.h"), header).map_err(|e| e.to_string())?;
        fs::write(out.join("Links.swift"), registry).map_err(|e| e.to_string())?;
        sources.push(out.join("Links.swift"));
        if development {
            fs::write(
                bundle.join("hello.sites"),
                development_sites(&map, &bytes, origin.as_ref())?,
            )
            .map_err(|e| e.to_string())?;
            if is_resident {
                fs::write(
                    bundle.join("hello.selections"),
                    map.selection_table(&bytes, app_dir)?,
                )
                .map_err(|e| e.to_string())?;
            }
        }
        images::refresh_assets(
            &bundle,
            app_dir,
            &map,
            images
                || canvas
                || media
                || !hooks.app_fonts.is_empty()
                || selection::drag_assets(&plan),
        )?;
        haptics.stage(&bundle)?;
        publication::stage_font_stacks(&bundle, &plan)?;
        delivery::stage_bundle_assets(
            &bundle,
            delivery_json.as_deref(),
            origin.as_ref(),
            &bytes,
            app_bytecode.as_deref(),
        )?;
        if app == "notes" {
            fs::write(bundle.join("fixtures.json"), "[]").map_err(|e| e.to_string())?;
        }
        let (scene_h, scene_swift) = own.scene_headers(
            flags.scene_admission,
            vectors,
            native_hints,
            typography,
            images || companion,
        );
        fs::write(out.join("Scene.h"), scene_h).map_err(|e| e.to_string())?;
        fs::write(out.join("Scene.swift"), scene_swift).map_err(|e| e.to_string())?;
        motion::emit_wire_sources(
            &out,
            own.is_tier2(),
            hooks.box_shadow,
            hooks.motion,
            &mut sources,
        )?;
        sources.push(out.join("Scene.swift"));
        sources.group(
            "swift",
            &["Applier", "ApplierTake", "ApplierApply", "Snapshot"],
        );
        sources.push(root().join("apple/scene/SceneReads.swift"));
        if simulator_dev && own.packages.selected() && !own.packages.can_reuse_host() && !hooks.sdui
        {
            cache = out.parent().map(Path::to_owned);
            jobs = own.packages.simulator_jobs(&out, &manifest.id)?;
        }
        if transport {
            let carrier_prefix = if worker_engine {
                Some("exact_worker_")
            } else {
                selected_inputs.map(captured_inputs::CapturedInputs::prefix)
            };
            transport::select(
                &plan,
                cache.as_deref().unwrap_or(&out),
                jobs.as_ref().map_or(&out, |j| &j.transport),
                &sdk,
                &triple,
                development,
                carrier_prefix,
                dynamic_core,
                &mut sources,
            )?;
        }
        hooks.attach_window_sources(&mut sources);
        hooks
    } else {
        sources.push(root().join("apple/swift/Reference.swift"));
        swift_hooks::SwiftHooks {
            typography,
            native_hints,
            document_head: is_resident,
            colour_scopes: is_resident,
            alerts: is_resident,
            visual_effects: is_resident,
            snap: is_resident,
            hrefs: is_resident,
            viewport: is_resident,
            ..Default::default()
        }
    };
    publication::add_launch_sources(&mut sources, &out, options, launch_marks, audit_launch)?;
    let result = swift_link::compile_and_link(
        &swift_link::SwiftLinkInputs {
            flags,
            shared_host,
            manifest: &manifest,
            app,
            app_dir,
            out: &out,
            bundle: &bundle,
            executable: &executable,
            names: &names,
            identifier: &identifier,
            versions,
            sdk_name,
            sdk: &sdk,
            triple: &triple,
            minimum_os: &minimum_os,
            swift_cache_root: cache.as_deref().unwrap_or(&out),
            combined_simulator: simulator_dev && cache.is_some(),
            jobs: jobs.as_ref(),
            archive_root: &archive_root,
            options,
            platform,
            flavor,
            compile_only,
            unused,
            observed,
            launch_marks,
            launch_link,
            multiple_scenes,
            resident,
            canvas_product,
            origin: origin.as_ref(),
            probe,
            selected_inputs,
            app_worlds: &app_worlds,
            two_contacts: !contact_surfaces.is_empty(),
            delivery_json: delivery_json.as_deref(),
            auth: auth.as_deref(),
            own: &own,
            hooks,
            keyboard_host,
            session_archive,
            catalogue: &catalogue,
            piece,
        },
        sources,
        action,
    )?;
    if let (Some(stage), Some(_)) = (stage, &result) {
        let record = stage.path().join("product.json");
        exact_native_cache::publish(stage, &[(&bundle, &out), (&record, &out)], None, |_| Ok(()))?;
    }
    Ok(result)
}

#[path = "../../transport/build.rs"]
mod transport;
pub use transport::{byte_specimens, carrier_bindings};

#[cfg(test)]
#[path = "launch_link_tests.rs"]
mod launch_link_tests;

#[cfg(test)]
mod origin_tests;

#[cfg(test)]
mod origin_product_tests;
