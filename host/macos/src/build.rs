//! Core-product selection, Swift compilation, and atomic `.app` assembly for macOS (`LLP 1252` D1).

#[path = "compatibility.rs"]
mod compatibility;
#[path = "prebuilt.rs"]
mod prebuilt;
pub const HOST_PACK_ERROR: &str = "macOS host pack: ";
#[path = "publish.rs"]
mod publish;
use publish::{copy_dir_recursive, directory_bytes};

pub use crate::links::emit_links;
use crate::package::{self, run_tool, MacosPackage, ReleaseOptions};
pub use crate::select::{macos_target_triple, select_for_plan, swift_target_triple, SelectedPlan};
use crate::{plist::render_plan_plist, select, MacosAppConfig, MacosBuildOptions, MacosProduct};
use exact_apple_tool::{
    build::{
        account_origin::{Account, ACCOUNT_SIGNING_REMEDY},
        build_target_core_archive, build_target_dynamic_core_archive,
        build_target_origin_archive_with_options, build_target_world_archive_with_options,
        compile_macos_release, core_archive_recipe, delivery, link_swift_product,
        native_views::{local, reuse, sign_frameworks},
        prebuilt::compile_clock_object,
        scene_headers,
    },
    reject_if, root, run_swift, sdk_tool, selection, strings,
};
use exact_plan::Plan;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// Swift files linked into every app, development host and signed window exercise.
pub const HOST_SOURCES: &[&str] = &[
    "App.swift",
    "Snapshot.swift",
    "../../../apple/scene/SceneReads.swift",
    "SessionView.swift",
    "Applier.swift",
    "Text.swift",
    "IdentifiedView.swift",
    "Borders.swift",
    "Controls.swift",
    "Input.swift",
    "WindowHit.swift",
];

/// Compile `app_dir/app.contract`, returning either an ordinary plan or a local-first Origin
/// collection envelope (`apps/notes/fixtures/local`, `LLP 1172.026.006`).
pub fn compile_app_or_origin(app_dir: &Path) -> Result<(Plan, Vec<u8>, Option<Vec<u8>>), String> {
    let (plan, _, envelope, _) = compile_mapped_app(app_dir, None).map_err(|e| e.to_string())?;
    let bytes = plan.encode();
    Ok((plan, bytes, envelope))
}

fn compile_mapped_app(
    app_dir: &Path,
    inputs: Option<&mut Vec<PathBuf>>,
) -> Result<(Plan, contract::SourceMap, Option<Vec<u8>>, Option<Account>), BuildError> {
    let entry = app_dir.join("app.contract");
    if !entry.is_file() {
        return Err(BuildError::Admission(format!(
            "missing {}; run `exact build macos` in a Contract app directory",
            entry.display()
        )));
    }
    let mut session = contract::CompileSession::new();
    let compile = |session: &mut contract::CompileSession| {
        session.compile_path_ported_for_target(&entry, "macos")
    };
    let result = if let Some(inputs) = inputs {
        let (result, paths) = session.observe_source_paths(compile);
        inputs.extend(paths);
        result
    } else {
        compile(&mut session)
    };
    match result
        .map_err(|errors| BuildError::Admission(contract::format_compile_errors(&errors)))?
    {
        contract::PortCompiled::Ordinary(mut plan, map) => {
            crate::admit::select_scroll_views(&mut plan, &map);
            Ok((plan, map, None, None))
        }
        contract::PortCompiled::Collection(coll) => {
            let account = crate::admit::collection_product(&coll);
            let plan = coll.plan.into_plan();
            match account {
                Ok(account) => Ok((plan, coll.map, Some(coll.envelope), account)),
                Err(message) => {
                    let refusal = crate::admit::keyed("host.macos.collection", message);
                    Err(presentation(plan, coll.map, vec![refusal]))
                }
            }
        }
    }
}

/// Compile `app_dir/app.contract` (resolving sibling `.forma` / `.contract` files via `contract`).
pub fn compile_app_plan(app_dir: &Path) -> Result<(Plan, Vec<u8>), String> {
    let (plan, bytes, _) = compile_app_or_origin(app_dir)?;
    Ok((plan, bytes))
}

fn resolve(path: &Path) -> Result<PathBuf, String> {
    path.canonicalize()
        .map_err(|e| format!("resolve {}: {e}", path.display()))
}

// Clang records module paths in its cache. An alias of the same directory
// can otherwise import a module twice when rebuilding the bridging header.
fn compiler_work_dir(output: &Path) -> Result<PathBuf, String> {
    let work = output.join("work");
    fs::create_dir_all(&work).map_err(|e| format!("create {}: {e}", work.display()))?;
    let path = resolve(&work)?;
    reject_if!(path.to_str().is_none() =>
        "choose a build directory with a UTF-8 path");
    Ok(path)
}

fn compile_clock(
    work_dir: &Path,
    minimum_os: &str,
    reuse_host: bool,
) -> Result<(String, String, PathBuf), String> {
    let sdk = sdk_tool("xcrun", &strings(&["--sdk", "macosx", "--show-sdk-path"]))
        .map_err(|e| format!("locate macOS SDK: {e:?}"))?;
    let swift_triple = swift_target_triple(minimum_os);
    let clock_o = compile_clock_object("macosx", &swift_triple, &sdk, work_dir, reuse_host)
        .map_err(|e| format!("compile macOS Clock.c: {e:?}"))?;
    Ok((sdk, swift_triple, clock_o))
}

fn swift_driver(triple: &str, sdk: &str) -> Vec<String> {
    strings(&["--sdk", "macosx", "swiftc", "-target", triple, "-sdk", sdk])
}

fn swift_imports(work: &Path) -> Vec<String> {
    strings(&[
        "-parse-as-library",
        "-swift-version",
        "5",
        "-import-objc-header",
        work.join("Bridge.h").to_str().unwrap(),
        "-I",
        work.to_str().unwrap(),
        "-I",
        root().join("apple/include").to_str().unwrap(),
    ])
}

fn frameworks(s: &SelectedPlan) -> Vec<String> {
    let mut names = vec!["AppKit", "CoreText", "QuartzCore", "Security"];
    names.extend(s.archive_plan.images.then_some("ImageIO"));
    names.extend(s.webview.then_some("WebKit"));
    names.extend((s.video || s.worlds).then_some("AVFoundation"));
    names.extend(s.video_controls.then_some("AVKit"));
    if s.worlds {
        names.extend(["Metal", "MetalPerformanceShaders", "GameController"]);
    }
    names
        .into_iter()
        .flat_map(|name| strings(&["-framework", name]))
        .collect()
}

fn host_sources(s: &SelectedPlan, work: &Path, calls: bool) -> Vec<PathBuf> {
    let ws = root();
    let dir = ws.join("host/macos/swift");
    let mut sources: Vec<_> = HOST_SOURCES.iter().map(|f| dir.join(f)).collect();
    // Swift can ignore the AppKit version in DragLinks and TabStrip after an unversioned
    // canImport(AppKit) in Scene.swift or a package.
    sources.extend([work.join("Links.swift"), work.join("Scene.swift")]);
    let chrome = s.has_window_registry();
    let shadow = s.box_shadow && s.native_hints;
    let rules = chrome || s.has_menu_host() || s.field || s.field_keys;
    for (enabled, name) in [
        (rules, "WorkspaceRules"),
        (s.workspace, "Documents"),
        (calls, "Calls"),
        (s.scroll, "Scroll"),
        (s.scroll, "ScrollReports"),
        (s.scroll, "RowRecycle"),
        (s.router, "Router"),
        (s.dialogs, "Dialogs"),
        (s.has_menu_host(), "Menus"),
        (s.form_controls && s.native_hints, "FormControls"),
        (shadow, "BoxShadow"),
        (chrome, "Chrome"),
        (s.field, "DragDrop"),
        (s.origin && s.account.is_none(), "OriginStartup"),
        (s.video, "VideoView"),
        (s.video_controls, "VideoControls"),
        (s.worlds, "WorldView"),
        (s.field, "Field"),
        (s.field && s.recipient_fields, "Recipients"),
        (s.tier2, "GlyphText"),
        (s.archive_plan.images, "Images"),
        (s.vectors, "Vectors"),
        (s.transport, "TransportHost"),
        (s.clock, "Wake"),
        (s.custom_fonts, "Fonts"),
        (s.archive_plan.development, "ControlServer"),
    ] {
        if enabled {
            sources.push(dir.join(format!("{name}.swift")));
        }
    }
    if let Some(account) = &s.account {
        account.appkit_sources(&mut sources);
    }
    for (enabled, path) in [
        (s.native_views, "apple/native-views/NativeViewHost.swift"),
        (s.worker_engine, "apple/worker/CoreTextMeasure.swift"),
        (s.tier2, "apple/selection/GlyphLayout.swift"),
        (
            s.webview,
            "modules/packages/webview/swift/ExactWebView.swift",
        ),
        (s.worlds, "apple/world/swift/WorldAudio.swift"),
        (s.worlds, "apple/world/swift/WorldGamepads.swift"),
        (s.vectors, "apple/vectors/swift/VectorRecord.swift"),
        (s.transport, "apple/transport/Carrier.swift"),
    ] {
        if enabled {
            sources.push(ws.join(path));
        }
    }
    if shadow {
        sources.push(work.join("ShadowWire.swift"));
    }
    if s.tier2 {
        sources.push(work.join("ExglWire.swift"));
    }
    sources
}

// Product and cached development hosts must agree on the selected scene and bridge.
fn write_host_headers(
    work: &Path,
    selected: &SelectedPlan,
    (header, swift): (String, String),
    template: bool,
) -> Result<(), String> {
    let plan = &selected.archive_plan;
    let (c, swift_scene) = scene_headers(
        selected.scene_admission,
        plan.catalogue.starts_with("rust-vectors"),
        selected.native_hints,
        selected.typography || selected.archive_plan.images,
        plan.images,
        plan.tier2,
    );
    let write =
        |file: &str, text: &str| fs::write(work.join(file), text).map_err(|e| e.to_string());
    write("Scene.h", c)?;
    write("Scene.swift", swift_scene)?;
    if selected.tier2 {
        write("ExglWire.swift", exact_scene::EXGL_SWIFT)?;
    }
    if selected.box_shadow && selected.native_hints {
        write("ShadowWire.swift", exact_scene::SHADOW_SWIFT)?;
    }
    let copy = |dir: &str, file: &str| {
        fs::copy(root().join(dir).join(file), work.join(file))
            .map_err(|e| format!("copy {file}: {e}"))
    };
    if selected.worlds {
        copy("apple/world/include", "exact_world.h")?;
        if plan.development {
            copy("apple/world/include", "exact_world_snapshot.h")?;
        }
    }
    if selected.transport {
        copy("apple/transport", "Carrier.h")?;
    }
    write("Links.h", &header)?;
    write("Links.swift", &swift)?;
    let mut bridge = String::from(if template { "#pragma once\n" } else { "" });
    for (enabled, name) in [
        (plan.geometry_observers, "EXACT_GEOMETRY_OBSERVERS"),
        (selected.native_hints, "NATIVE_HINTS"),
        (selected.scene_admission, "SCENE_ADMISSION"),
        (plan.images, "IMAGES"),
        (selected.vectors, "VECTORS"),
    ] {
        if enabled {
            bridge.push_str(&format!("#define {name} 1\n"));
        }
    }
    bridge.push_str("#include \"Session.h\"\n#include \"Clock.h\"\n#include \"Links.h\"\n");
    write("Bridge.h", &bridge)
}

fn development_flags() -> Vec<String> {
    strings(&["-Onone", "-D", "DEVELOPMENT"])
}

fn swift_job_flags(work: &Path, release: bool, help: &str) -> Vec<String> {
    let mut flags = if release {
        strings(&["-Osize", "-g", "-emit-object"])
    } else {
        development_flags()
    };
    flags.push("-whole-module-optimization".into());
    // Swift keys the job on the precompiled header path. Give it a stable
    // directory under the build lock, outside the disposable generation.
    flags.extend(reuse::swift_cache_options(work, help));
    flags
}

#[cfg(all(test, unix))]
#[path = "build_tests.rs"]
mod tests;

/// Build an atomic native macOS `.app` bundle for the Contract app at `app_dir`.
pub fn build_app(app_dir: &Path, options: &MacosBuildOptions) -> Result<MacosProduct, String> {
    build_artifacts(app_dir, options, &ReleaseOptions::default())
        .map(|(product, _)| product)
        .map_err(|e| e.to_string())
}

/// A target refusal is actionable even on a machine with a working toolchain.
#[derive(Debug)]
pub enum BuildError {
    Admission(String),
    AppleSignIn,
    EntitlementsConflict(PathBuf, SigningConflict),
    Presentation(Box<PresentationFailure>),
    Tool(String),
}

#[derive(Debug)]
pub enum SigningConflict {
    Plist(&'static str),
    BlockedDigest,
}

/// The same compiled source that produced the refused bindings and handlers.
pub struct PresentationFailure {
    pub plan: Plan,
    pub map: contract::SourceMap,
    pub refusals: Vec<crate::MacosAdmissionRefusal>,
}

fn presentation(
    plan: Plan,
    map: contract::SourceMap,
    refusals: Vec<crate::MacosAdmissionRefusal>,
) -> BuildError {
    BuildError::Presentation(Box::new(PresentationFailure {
        plan,
        map,
        refusals,
    }))
}

impl std::fmt::Debug for PresentationFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PresentationFailure")
            .field("refusals", &self.refusals)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AppleSignIn => write!(
                f,
                "Sign in with Apple needs a provisioning profile that the Mac builder cannot embed. Run `exact build macos --unsigned` and sign externally. {APPLE_SIGN_IN_PROFILE}"
            ),
            Self::EntitlementsConflict(path, SigningConflict::Plist(reason)) => write!(
                f,
                "Exact preserved `{}` because {reason}. Move the plist aside and rebuild to regenerate it, or choose another `--out` directory.",
                path.display()
            ),
            Self::EntitlementsConflict(path, SigningConflict::BlockedDigest) => write!(
                f,
                "Exact cannot write the digest because `{}` is not a regular file. Move that entry aside along with `{}` if present. Rebuild to regenerate both files, or choose a fresh `--out` directory.",
                publish::digest_path(path).display(),
                path.display()
            ),
            Self::Admission(message) | Self::Tool(message) => f.write_str(message),
            Self::Presentation(failure) => {
                for (idx, refusal) in failure.refusals.iter().enumerate() {
                    if idx > 0 {
                        f.write_str("\n")?;
                    }
                    f.write_str(&refusal.message)?;
                    if let Some(hint) = &refusal.guidance {
                        if !refusal.message.ends_with(hint) {
                            write!(f, "; fix: {hint}")?;
                        }
                    }
                }
                Ok(())
            }
        }
    }
}

pub const APPLE_SIGN_IN_PROFILE: &str = r#"The external signer must embed a matching Mac development or Mac App Store provisioning profile with com.apple.developer.applesignin = ["Default"]. A Developer ID profile cannot authorize Sign in with Apple."#;

struct PresentedApp {
    plan: Plan,
    map: contract::SourceMap,
    plan_bytes: Vec<u8>,
    plan_digest: String,
    origin_envelope: Option<Vec<u8>>,
    account: Option<Account>,
    packages: local::Packages,
    resources: crate::resources::Resources,
}

impl PresentedApp {
    fn select(&self, config: &mut MacosAppConfig, release: bool) -> SelectedPlan {
        config.url_schemes = self.packages.url_schemes();
        if let Some(account) = &self.account {
            config.worker_engine = false;
            config.url_schemes.push(account.callback_scheme().into());
        }
        let mut selected = select::select_with_modules(
            &self.plan,
            config,
            release,
            self.packages.local_views(),
            self.packages.calls,
        );
        if self.origin_envelope.is_some() {
            selected.origin = true;
            selected.archive_plan.ibex_carrier = false;
            selected.no_std = false;
            selected.styled_measure = true;
            selected.captured = None;
            selected.archive_plan.piece = if let Some(account) = &self.account {
                // The account door owns the carrier and supplies exactTime.
                selected.account = Some(account.clone());
                selected.transport = false;
                selected.archive_plan.wall_clock = false;
                "account-origin".into()
            } else {
                "origin".into()
            };
            // `exact-apple-origin` supports the full capability-selected scene catalogue
            // (vectors, images, native hints, dialogs, typography, scene admission) on macOS,
            // while keeping `tier2` and `custom_fonts` off until wired into Origin.
            selected.archive_plan.tier2 = false;
            selected.tier2 = false;
            selected.custom_fonts = false;
        }

        selected
    }

    fn framed(&self) -> bool {
        self.plan_bytes.starts_with(crate::bundle_plan::MAGIC)
    }

    // Both builders write into a private bundle before signing and publication.
    fn stage(
        &self,
        app: &Path,
        contents: &Path,
        config: &MacosAppConfig,
        vectors: bool,
    ) -> Result<(), String> {
        let dir = contents.join("Resources");
        let write = |name: &str, bytes: &[u8]| {
            fs::write(dir.join(name), bytes).map_err(|e| format!("write {name}: {e}"))
        };
        if let Some(envelope) = &self.origin_envelope {
            write("origin.plan", envelope)?;
        } else {
            write("plan.bin", &self.plan_bytes)?;
        }
        if vectors {
            let bytes = exact_vector::bake_uikit(&self.plan)
                .map_err(|e| format!("bake vectors.bin: {e}"))?;
            write("vectors.bin", &bytes)?;
        }
        let fonts =
            self.origin_envelope.is_none() && exact_core_link::plan_uses_custom_fonts(&self.plan);
        if fonts {
            if let Some(json) = exact_core_link::serialize_custom_font_stacks(&self.plan) {
                write("font-stacks.json", &json)?;
            }
        }
        copy_dir_recursive(&app.join("assets"), &dir.join("assets"))?;
        self.resources.stage(contents)?;
        let plist = render_plan_plist(
            config,
            fonts && dir.join("assets/fonts").is_dir(),
            &self.plan,
            &self.packages,
            self.framed().then_some(&self.plan_digest),
        )?;
        fs::write(contents.join("Info.plist"), plist).map_err(|e| e.to_string())
    }
}

pub fn record_signing_plan(
    result: &mut serde_json::Value,
    app_dir: &Path,
    unsigned: bool,
    blockers: &mut Vec<String>,
) -> Result<Option<&'static str>, String> {
    // A plan checks signing inputs without staging or validating bundle resources.
    if !app_dir.join("modules").is_dir()
        || !contract::Manifest::read(app_dir)?.json["grants"]
            .as_array()
            .is_some_and(|grants| grants.iter().any(|g| g == local::APPLE_SIGN_IN))
    {
        return Ok(None);
    }
    let (plan, ..) = compile_mapped_app(app_dir, None).map_err(|e| e.to_string())?;
    let packages = local::macos(&plan, app_dir)?;
    if packages.apple_sign_in {
        result["entitlements"] = crate::plist::module_entitlements(&packages).into();
        if unsigned {
            result["steps"] = serde_json::json!([APPLE_SIGN_IN_PROFILE]);
            return Ok(Some(APPLE_SIGN_IN_PROFILE));
        }
        blockers.push(BuildError::AppleSignIn.to_string());
    }
    Ok(None)
}

fn compile_presented_app(
    app_dir: &Path,
    inputs: Option<&mut Vec<PathBuf>>,
) -> Result<PresentedApp, BuildError> {
    let (plan, map, envelope, account) = compile_mapped_app(app_dir, inputs)?;
    if let Some((full, sites)) = map.unpruned() {
        crate::admit::check_macos_plan(full, app_dir, Some(sites), false, true)
            .map_err(|errors| presentation(full.clone(), sites.clone(), errors))?;
    }
    let (refusals, _) = crate::admit::plan_refusals(&plan, app_dir, envelope.is_some());
    if !refusals.is_empty() {
        return Err(presentation(plan, map, refusals));
    }
    let (plan_bytes, plan_digest) = crate::bundle_plan::encode(&plan, envelope.as_deref());
    Ok(PresentedApp {
        map,
        resources: crate::resources::plan(app_dir).map_err(BuildError::Admission)?,
        packages: local::macos(&plan, app_dir).map_err(BuildError::Admission)?,
        plan_bytes,
        plan_digest,
        plan,
        origin_envelope: envelope,
        account,
    })
}

impl From<String> for BuildError {
    fn from(message: String) -> Self {
        Self::Tool(message)
    }
}

/// Compile and check all requested products in one private generation.
pub fn build_artifacts(
    app_dir: &Path,
    options: &MacosBuildOptions,
    release: &ReleaseOptions<'_>,
) -> Result<(MacosProduct, Option<MacosPackage>), BuildError> {
    reject_if!(!options.release && (release.dmg || release.notary_profile.is_some()) =>
        "packaging requires a macOS release");
    if let Some(profile) = release.notary_profile {
        let id = package::identity(options.signing_identity.as_deref());
        reject_if!(profile.trim().is_empty() || options.unsigned || matches!(id, None | Some("-")) =>
            "notarization requires a keychain profile and a Developer ID identity");
    }
    reject_if!(!cfg!(target_os = "macos") =>
        "building a native macOS .app requires macOS with the Xcode macOS SDK");
    let app_dir = resolve(app_dir)?;
    let mut config = MacosAppConfig::load(&app_dir).map_err(BuildError::Admission)?;
    if let Some(id) = &options.bundle_id_override {
        config.bundle_id = id.clone();
    }
    if let Some(v) = &options.version_override {
        config.version = v.clone();
    }
    if let Some(b) = &options.build_number_override {
        config.build_number = b.clone();
    }
    config.validate()?;

    let compiled = compile_presented_app(&app_dir, None)?;
    if compiled.packages.apple_sign_in && (!options.unsigned || options.signing_identity.is_some())
    {
        return Err(BuildError::AppleSignIn);
    }
    if compiled.account.is_some() && options.signing_identity.is_some() {
        return Err(BuildError::Admission(format!(
            "{ACCOUNT_SIGNING_REMEDY} Use --unsigned instead of --sign-identity, then embed the profile and sign the bundle."
        )));
    }
    build_compiled(&app_dir, config, options, compiled, release, None, None)
}

fn build_compiled(
    app_dir: &Path,
    mut config: MacosAppConfig,
    options: &MacosBuildOptions,
    compiled: PresentedApp,
    release: &ReleaseOptions<'_>,
    generation: Option<u64>,
    mut decision: Option<(&Path, serde_json::Value)>,
) -> Result<(MacosProduct, Option<MacosPackage>), BuildError> {
    let plan = &compiled.plan;
    let origin = compiled.origin_envelope.as_deref();
    let documents =
        crate::reader::documents(plan, app_dir, origin.is_some()).map_err(BuildError::Admission)?;
    let packages = &compiled.packages;
    let use_pack = release.host_pack.is_some() || release.export_host_pack;
    config.validate_workspace(plan)?;
    let launch_sources = crate::launch::sources(app_dir, &config.launch)?;
    let manifest = contract::Manifest::read(app_dir)?;
    manifest.admit_data_actor(!use_pack && origin.is_none(), !options.release)?;
    let ibc = crate::calls::compile_mapped(
        plan,
        app_dir,
        Some(&compiled.map),
        &config,
        origin.is_some(),
        options.release,
    )?;
    let mut selected = compiled.select(&mut config, options.release);
    selected.archive_plan.data_actor = manifest.data_actor().map(str::to_owned);
    if config.store {
        selected.archive_plan.mac_store = Some(app_dir.join("store.rs"));
        selected.archive_plan.mac_store_package =
            crate::calls::store_package(app_dir, &config, use_pack)?;
    }
    let linked = crate::links_optional::list_placement_prefix(&selected).is_some();
    crate::admit::check_list_placement(plan, linked).map_err(|r| r.message)?;
    let mut out_dir = options
        .out_dir
        .clone()
        .unwrap_or_else(|| app_dir.join(".exact/build/macos"));
    compiled.resources.check_output(&out_dir)?;
    // Keep build caches outside the disposable generation.
    let work_dir = compiler_work_dir(&out_dir)?;
    if let Some(id) = generation {
        out_dir = out_dir.join(format!("app-gen-{id}"));
        fs::create_dir_all(&out_dir).map_err(|e| format!("create {}: {e}", out_dir.display()))?;
    }

    let lock = fs::File::create(work_dir.join(".mac-build.lock")).map_err(|e| e.to_string())?;
    lock.try_lock().map_err(|e| {
        format!(
            "lock {}: {e}. Choose a separate build directory",
            work_dir.display()
        )
    })?;
    let stage = package::private_stage(&out_dir, ".mac-build-")?;
    let stage_root = stage.path();
    let exec_name = config.executable_name();
    let stage_bundle = stage_root.join(format!("{exec_name}.app"));
    let published = |file: &Path| out_dir.join(file.file_name().unwrap());
    let entitlements = if packages.apple_sign_in {
        // Refuse before compiling native code. Publication checks again in case of a later edit.
        let file = publish::signing_input(&stage_bundle);
        publish::check_signing_input(published(&file), true)?;
        file
    } else {
        work_dir.join("ModuleEntitlements.plist")
    };
    let mut delivery_header = String::new();
    let mut delivery_sources = Vec::new();
    let delivery_json = delivery::prepare(
        app_dir,
        &mut delivery_header,
        &mut delivery_sources,
        packages,
    )
    .map_err(|e| format!("configure Mac updates: {e:?}"))?;
    reject_if!(delivery_json.is_some() && selected.origin =>
        "macOS signed updates require an ordinary plan. Remove delivery.json from this Origin build.");
    reject_if!(use_pack && (selected.origin || delivery_json.is_some() || app_has_worlds(app_dir)?) =>
        "macOS host packs need a single Core archive. Omit host-pack flags for Origin, delivery or Metal world builds.");
    let pack_dir = stage_root.join(prebuilt::DIRECTORY);
    let world_build = if !selected.origin {
        build_target_world_archive_with_options(
            app_dir,
            macos_target_triple(),
            &work_dir,
            options.release,
            !options.release,
        )
        .map_err(|e| format!("build macOS Metal world archive: {e:?}"))?
    } else {
        None
    };
    let world_archive = world_build.map(|(archive, _)| archive);
    if world_archive.is_some() {
        selected.worlds = true;
        selected.archive_plan.worlds = true;
        selected.no_std = false;
        selected.styled_measure = true;
    }

    let ordinary_core = !selected.origin && !selected.worlds && delivery_json.is_none();
    if !ordinary_core || use_pack || generation.is_some() {
        selected.worker_engine = false;
    }
    let framed = compiled.framed();
    let (mut links_h, mut links_swift) =
        crate::links::emit_with_updates(&selected, delivery_json.is_some(), ibc.is_some(), framed);
    links_h.push_str(&delivery_header);

    // Origin, stores, worlds and signed updates can supply app-specific host inputs.
    let local_dev = !options.release && ordinary_core && manifest.data_actor().is_none();
    let reuse_host =
        local_dev && !config.store && launch_sources.is_empty() && packages.can_reuse_host();
    let share = local_dev
        && !use_pack
        && decision.is_some()
        && packages.shares_compiler_work()
        && (reuse_host || ((config.store || !launch_sources.is_empty()) && !packages.selected()));

    // Shared Rust and Swift builds have disjoint outputs and can run together.
    enum Archive {
        Built(PathBuf),
        Shared { core: PathBuf, links: String },
    }
    let build_archive = |work: &Path, selected: &SelectedPlan, links: &str| {
        prebuilt::archive(work, stage_root, selected, links, release)
    };
    let mut layers = None;
    let archive = if let Some(envelope) = origin {
        let (archive, header, swift) = build_target_origin_archive_with_options(
            &work_dir,
            envelope,
            selected.clock,
            &selected.archive_plan,
        )
        .map_err(|e| format!("build macOS Origin staticlib: {e:?}"))?;
        links_h.push_str(&header);
        links_swift.push_str("\n// Origin link registry\n");
        links_swift.push_str(&swift.replace("import AppKit\n", ""));
        Archive::Built(archive)
    } else {
        let mut links_source = selected
            .core_links(plan, reuse_host || share)
            .map_err(|raw| crate::admit::link_refusal(raw).message)?;
        if delivery_json.is_some() {
            exact_core_link::enable_plan_updates(&mut links_source);
        }
        if share {
            layers = decision
                .as_ref()
                .and_then(|(output, _)| publish::native_workspace(&root(), output, &links_source));
        }
        if let Some((core, _, _)) = &layers {
            if let Some(package) = &mut selected.archive_plan.mac_store_package {
                package.local_target(&work_dir);
            }
            Archive::Shared {
                core: core.clone(),
                links: links_source,
            }
        } else {
            Archive::Built(build_archive(&work_dir, &selected, &links_source)?)
        }
    };

    let local_work = work_dir;
    let work_dir = layers
        .as_ref()
        .map_or(&local_work, |(_, swift, _)| swift)
        .clone();
    if let Some((_, report)) = &mut decision {
        report["native_cache"] = match &layers {
            Some((core, _, _)) => serde_json::json!({
                "scope": "shared", "core_slot": core.file_name().and_then(|s| s.to_str()),
            }),
            None => serde_json::json!({"scope": "local"}),
        };
    }

    // 2. Write matching Scene.h / Scene.swift, Links.h / Links.swift, and Bridge.h.
    let ws = root();
    let update_archive = delivery_json
        .as_ref()
        .map(|_| delivery::target_archive(&selected.archive_plan))
        .transpose()
        .map_err(|e| format!("build Mac update archive: {e:?}"))?;
    write_host_headers(&work_dir, &selected, (links_h, links_swift), false)?;

    // 3. Compile Clock.c and link the Swift AppKit presenter against the single Rust archive.
    let (sdk, swift_triple, clock_o) = compile_clock(&work_dir, &config.minimum_os, reuse_host)?;

    let contents_dir = stage_bundle.join("Contents");
    let macos_dir = contents_dir.join("MacOS");
    let resources_dir = contents_dir.join("Resources");
    fs::create_dir_all(&macos_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&resources_dir).map_err(|e| e.to_string())?;

    let stage_exec = macos_dir.join(&exec_name);
    if selected.webview {
        crate::reader::bundle(&documents, &resources_dir)?;
    }
    let mut swift_sources = host_sources(&selected, &work_dir, ibc.is_some() || config.store);
    swift_sources.extend(launch_sources);
    swift_sources.extend(delivery_sources);
    let driver = swift_driver(&swift_triple, &sdk);
    let help = sdk_tool(
        "xcrun",
        &strings(&["--sdk", "macosx", "swiftc", "-help-hidden"]),
    )
    .map_err(|e| format!("query macOS Swift compiler: {e:?}"))?;
    let mut clipboard_args = Vec::new();
    let mut clipboard_links = Vec::new();
    if selected.archive_plan.clipboard_writer {
        exact_apple_tool::build::clipboard::attach(
            &work_dir,
            &sdk,
            &swift_triple,
            &work_dir,
            &mut clipboard_args,
            reuse_host.then_some(&mut clipboard_links),
        )
        .map_err(|e| format!("compile macOS clipboard adapter: {e:?}"))?;
        swift_sources.push(ws.join("apple/clipboard/ClipboardCommands.swift"));
    }
    let ctx = local::Build {
        out: &work_dir,
        cache: &work_dir,
        resources: &resources_dir,
        sdk: &sdk,
        sdk_name: "macosx",
        triple: &swift_triple,
        has_exact_modules: selected.archive_plan.clipboard_writer,
    };
    let mut attach = || {
        packages.attach_swift(
            &ctx,
            &mut swift_sources,
            reuse_host.then_some(help.as_str()),
        )
    };
    let (archive, package_links) = match archive {
        Archive::Built(path) => (path, attach()?),
        Archive::Shared { core, links } => std::thread::scope(|scope| {
            let rust = scope.spawn(|| build_archive(&core, &selected, &links));
            let swift = attach();
            let archive = rust.join().map_err(|_| "macOS archive build panicked")??;
            Ok::<_, String>((archive, swift?))
        })?,
    };
    let mut swift_args = driver.clone();
    swift_args.extend_from_slice(&clipboard_args);
    swift_args.extend(swift_imports(&work_dir));
    swift_args.extend(swift_job_flags(&work_dir, options.release, &help));
    if selected.captured.is_some_and(|c| c.shown) {
        swift_args.extend(strings(&["-D", "CAPTURED_SHOWN"]));
    }
    if reuse_host {
        swift_args.extend(strings(&["-module-name", "ExactHost"]));
        let object = reuse::host_object(&work_dir, &swift_args, &swift_sources)
            .map_err(|e| format!("compile macOS Swift development host: {e:?}"))?;
        if layers.is_some() {
            let copy = tempfile::NamedTempFile::new_in(&local_work).map_err(|e| e.to_string())?;
            fs::copy(&object, copy.path()).map_err(|e| e.to_string())?;
            copy.persist(local_work.join("ExactHost.o"))
                .map_err(|e| e.to_string())?;
        }
        swift_args = driver.clone();
        swift_args.push(object.display().to_string());
    } else {
        swift_args.extend(swift_sources.iter().map(|src| src.display().to_string()));
    }
    if options.release {
        // The separate object build must resolve each provider's imported SDKs.
        for pair in package_links.windows(2) {
            if matches!(pair[0].as_str(), "-I" | "-F") {
                swift_args.extend_from_slice(pair);
            }
        }
        let link = compile_macos_release(
            packages,
            !config.launch.is_empty(),
            options.unsigned,
            &work_dir,
            swift_args,
        )
        .map_err(|e| format!("compile macOS Swift release object: {e:?}"))?;
        swift_args = driver;
        swift_args.extend(clipboard_args);
        swift_args.extend(link);
    }
    swift_args.extend(frameworks(&selected));
    swift_args.extend(strings(&["-Xlinker", "-dead_strip"]));
    for (enabled, symbol) in [
        (selected.worlds, "_exact_snapshot_admits_canvas"),
        (
            selected.origin && selected.account.is_none(),
            "_exact_apple_origin_start",
        ),
    ] {
        if enabled {
            swift_args.extend(strings(&["-Xlinker", "-u", "-Xlinker", symbol]));
        }
    }
    swift_args.extend(clipboard_links);
    swift_args.extend(package_links);
    swift_args.push(clock_o.display().to_string());
    swift_args.push(archive.display().to_string());
    for path in update_archive.iter().chain(&world_archive) {
        swift_args.push(path.display().to_string());
    }
    swift_args.extend(strings(&["-o", stage_exec.to_str().unwrap()]));
    link_swift_product(&mut swift_args, &work_dir, &stage_exec, selected.worlds)
        .map_err(|e| format!("compile/link macOS Swift host: {e:?}"))?;

    drop(layers);
    let dsym_archive = if options.release {
        let digest_prefix = &compiled.plan_digest[..12];
        let dsym_dir = stage_root.join(format!("{exec_name}-{digest_prefix}.app.dSYM"));
        package::checked(
            Command::new("/usr/bin/dsymutil")
                .arg(&stage_exec)
                .arg("-o")
                .arg(&dsym_dir),
            "dsymutil failed",
        )?;
        reject_if!(!dsym_dir.is_dir() =>
            "dsymutil produced no symbol bundle");
        let zip_path = stage_root.join(format!("{exec_name}-{digest_prefix}.dSYM.zip"));
        run_tool!("ditto", "-c", "-k", "--keepParent", &dsym_dir, &zip_path =>
            "ditto dSYM archive failed")?;
        package::checked(
            Command::new("/usr/bin/strip")
                .args(["-S", "-x"])
                .arg(&stage_exec),
            "strip -S -x failed",
        )?;
        Some(zip_path)
    } else {
        None
    };

    compiled.stage(app_dir, &contents_dir, &config, selected.vectors)?;
    let delivery_json =
        crate::links::updates::record_host(delivery_json, &selected, (plan, &compiled.plan_bytes))?;
    delivery::record(
        &resources_dir,
        delivery_json.as_deref(),
        "plan.bin",
        &compiled.plan_bytes,
        ibc.as_deref(),
        None,
    )
    .map_err(|e| format!("write Mac update manifest: {e:?}"))?;
    if let Some(bytes) = &ibc {
        fs::write(resources_dir.join("app.ibc"), bytes).map_err(|e| e.to_string())?;
    }
    let signed = !options.unsigned;
    let identity = package::identity(options.signing_identity.as_deref());
    let hardened_runtime = signed && identity.is_some();
    let capture = hardened_runtime && !packages.purposes.is_empty();
    if capture || packages.apple_sign_in {
        fs::write(&entitlements, crate::plist::module_entitlements(packages))
            .map_err(|e| e.to_string())?;
    }
    if signed {
        let identity = identity.unwrap_or("-");
        sign_frameworks(&contents_dir, identity, hardened_runtime)?;
        let mut sign_cmd = Command::new("/usr/bin/codesign");
        sign_cmd.args(["--force", "--sign", identity]);
        if hardened_runtime {
            sign_cmd.args(["--options", "runtime", "--timestamp"]);
            if capture {
                sign_cmd.arg("--entitlements").arg(&entitlements);
            }
        }
        package::checked(sign_cmd.arg(&stage_bundle), "codesign failed")?;
        package::verify(&stage_bundle)?;
    }
    if let Some(profile) = release.notary_profile {
        package::notarize(&stage_bundle, profile)?;
    }
    let executable_bytes = fs::metadata(&stage_exec).map_err(|e| e.to_string())?.len();
    let bundle_bytes = directory_bytes(&stage_bundle).map_err(|e| e.to_string())?;
    let plist = packages.apple_sign_in.then_some(entitlements.as_path());
    let mut product = MacosProduct {
        bundle: stage_bundle,
        executable: stage_exec,
        identifier: config.bundle_id,
        catalogue: selected.archive_plan.catalogue,
        piece: selected.archive_plan.piece,
        no_std: selected.no_std,
        signed,
        hardened_runtime,
        entitlements_path: plist.map(published),
        dsym_archive,
        executable_bytes,
        bundle_bytes,
        plan_digest: compiled.plan_digest,
    };
    let mut image = release
        .dmg
        .then(|| package::stage_image(&product, stage_root, identity, release.notary_profile))
        .transpose()?;
    let dmg = image.as_ref().map(|pkg| pkg.dmg.as_path());
    let pack = release.export_host_pack.then_some(pack_dir.as_path());
    let outputs = [plist, product.dsym_archive.as_deref(), dmg, pack];
    let mut artifacts = vec![(product.bundle.as_path(), out_dir.as_path())];
    for file in outputs.into_iter().flatten() {
        artifacts.push((file, &out_dir));
    }
    let record;
    if let Some((cache, report)) = decision {
        record = compatibility::record(stage_root, report, "dedicated", &product.plan_digest)?;
        artifacts.push((&record, cache));
    }
    publish::publish(stage, &artifacts)?;
    product.bundle = published(&product.bundle);
    product.executable = product.bundle.join("Contents/MacOS").join(exec_name);
    product.dsym_archive = product.dsym_archive.as_deref().map(published);
    if let Some(package) = &mut image {
        package.dmg = published(&package.dmg);
        package.dsym_archive.clone_from(&product.dsym_archive);
    }
    Ok((product, image))
}

/// Check whether `app_dir/app.json` declares any Metal `worlds`.
pub fn app_has_worlds(app_dir: &Path) -> Result<bool, String> {
    let manifest_path = app_dir.join("app.json");
    if !manifest_path.is_file() {
        return Ok(false);
    }
    let text = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("read {}: {e}", manifest_path.display()))?;
    let val: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| format!("parse {}: {e}", manifest_path.display()))?;
    Ok(val
        .get("worlds")
        .and_then(|w| w.as_object())
        .is_some_and(|obj| obj.values().any(|v| v.is_string())))
}

/// Compute the cache invalidation key for `ExactDevHost.app` (`LLP 1258.002` D2).
pub fn dev_host_cache_key(minimum_os: &str, swift_dir: &Path) -> Result<String, String> {
    let mut hash = Sha256::new();
    for field in [
        env!("CARGO_PKG_VERSION"),
        option_env!("EXACT_SOURCE_REVISION").unwrap_or_default(),
        minimum_os,
        macos_target_triple(),
    ] {
        hash.update(field);
        hash.update([0]);
    }
    crate::links::hash_shared_images(&mut hash);
    hash.update(crate::links_desktop::PICKER_VALUE);
    let apple = root().join("apple");
    for source in [
        "swift/Clock.c",
        "include/Clock.h",
        "include/Session.h",
        "transport/Carrier.h",
        "transport/Carrier.swift",
        "vectors/swift/VectorRecord.swift",
    ] {
        let path = apple.join(source);
        let bytes = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    }
    if swift_dir.is_dir() {
        let mut entries: Vec<PathBuf> = fs::read_dir(swift_dir)
            .map_err(|e| format!("read {}: {e}", swift_dir.display()))?
            .map(|entry| entry.map(|e| e.path()))
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        entries.retain(|p| p.extension().is_some_and(|ext| ext == "swift"));
        entries.sort();
        for path in entries {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                hash.update(name);
                hash.update([0]);
            }
            hash.update(fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?);
            hash.update([0]);
        }
    }
    Ok(format!("{:x}", hash.finalize()))
}

/// Stage a fresh stamped candidate `.app` bundle (without clobbering any running generation)
/// for `app_dir` (`LLP 1258.002` D2). When `generation` is `Some(n)`, stamps into
/// `<cache_dir>/ExactDevHost.app.gen-<n>` using a private staging directory so
/// the previous running app and its bundle remain untouched until the new candidate launches.
/// When `generation` is `None`, stages atomically into `<cache_dir>/ExactDevHost.app`.
pub fn build_or_stamp_dev_host_generation(
    app_dir: &Path,
    cache_dir: &Path,
    generation: Option<u64>,
) -> Result<MacosProduct, String> {
    build_dev_generation_observing(app_dir, cache_dir, generation, None)
}

/// Stamp a development generation with the foreground launcher's input observer.
pub fn build_dev_generation_observing(
    app_dir: &Path,
    cache_dir: &Path,
    generation: Option<u64>,
    inputs: Option<&mut Vec<PathBuf>>,
) -> Result<MacosProduct, String> {
    reject_if!(!cfg!(target_os = "macos") =>
        "building a native macOS dev host requires macOS with the Xcode macOS SDK");
    let app_dir = resolve(app_dir)?;

    let mut config = MacosAppConfig::load(&app_dir)?;
    let compiled = compile_presented_app(&app_dir, inputs).map_err(|e| e.to_string())?;
    if compiled.packages.apple_sign_in {
        return Err(BuildError::AppleSignIn.to_string());
    }
    let (compatible, mut report) =
        compatibility::requirements(&compiled, &config, &app_dir, app_has_worlds(&app_dir)?);
    if !compatible {
        config.validate()?;
        let options = MacosBuildOptions {
            out_dir: Some(cache_dir.to_path_buf()),
            ..Default::default()
        };
        let (product, _) = build_compiled(
            &app_dir,
            config,
            &options,
            compiled,
            &ReleaseOptions::default(),
            generation,
            Some((cache_dir, report)),
        )
        .map_err(|e| e.to_string())?;
        return Ok(product);
    }

    fs::create_dir_all(cache_dir).map_err(|e| e.to_string())?;
    let ws = root();
    let swift_dir = ws.join("host/macos/swift");
    let (templates, work_dir, lock) = publish::template_workspace(&ws, cache_dir)?;
    let current = templates.join(".dynamic-template");
    let template_bundle = current.join("ExactDevHost.template.app");
    let template_exec = template_bundle.join("Contents/MacOS/ExactDevHost");
    let vectors = selection::native(&compiled.plan, "Svg");
    config.name = "ExactDevHost".to_owned();
    let name = match generation {
        Some(id) => format!("ExactDevHost.app.gen-{id}"),
        None => "ExactDevHost.app".to_owned(),
    };
    let target_bundle = cache_dir.join(&name);
    let prepare = || {
        let stage = package::private_stage(cache_dir, ".stage-dev-")?;
        let candidate_bundle = stage.path().join(&name);
        let contents = candidate_bundle.join("Contents");
        let binaries = contents.join("MacOS");
        fs::create_dir_all(&binaries).map_err(|e| e.to_string())?;
        // Rust's macOS copy clones on APFS and falls back to a regular copy.
        fs::copy(&template_exec, binaries.join("ExactDevHost")).map_err(|e| e.to_string())?;
        fs::create_dir_all(contents.join("Resources")).map_err(|e| e.to_string())?;
        compiled.stage(&app_dir, &contents, &config, vectors)?;
        run_tool!("codesign", "--force", "--sign", "-", &candidate_bundle =>
            "codesign failed on dev host")?;
        Ok::<_, String>((stage, candidate_bundle))
    };
    // The candidate is private until both validation and signing pass.
    // Discard it if the template needs replacement.
    #[cfg(target_os = "macos")]
    let started = std::time::SystemTime::now();
    #[cfg(target_os = "macos")]
    let snapshot =
        |key: &str| compatibility::snapshot(&work_dir, &template_exec, &current, key, started);
    #[cfg(not(target_os = "macos"))]
    let snapshot = |_: &str| None::<(String, serde_json::Value)>;
    let valid = fs::read_to_string(current.join(".validated")).ok();
    let (host_key, cached, provisional) = std::thread::scope(|scope| {
        let pending = valid
            .as_ref()
            .filter(|_| template_exec.is_file())
            .map(|_| scope.spawn(prepare));
        let key = dev_host_cache_key(&config.minimum_os, &swift_dir)?;
        let cached = valid.and_then(|old| snapshot(&key).filter(|(now, _)| *now == old));
        let staged = pending
            .map(|job| job.join())
            .transpose()
            .map_err(|_| "Mac staging panicked")?;
        Ok::<_, String>((key, cached, staged))
    })?;
    let (manifest, mismatch) = if let Some((_, manifest)) = cached {
        report["validation"] = "snapshot".into();
        (manifest, None)
    } else {
        report["validation"] = "full".into();
        let (archive, manifest) = std::thread::scope(|scope| {
            let native = scope.spawn(|| compatibility::manifest(&host_key, &report));
            #[cfg(target_os = "macos")]
            compatibility::prepare_archive(&work_dir, &current, &ws)?;
            let archive = build_target_dynamic_core_archive(
                &work_dir,
                macos_target_triple(),
                Some(&config.minimum_os),
            )
            .map_err(|e| format!("build dynamic macOS core archive: {e:?}"))?;
            let mut manifest = native
                .join()
                .map_err(|_| "macOS toolchain check panicked")??;
            let path = archive.strip_prefix(&work_dir).map_err(|e| e.to_string())?;
            manifest["archive_path"] = serde_json::json!(path);
            manifest["archive"] = prebuilt::digest(&archive)?.into();
            Ok::<_, String>((archive, manifest))
        })?;
        let mismatch =
            compatibility::mismatch(&current, &template_exec, &manifest).map(str::to_owned);
        if let Some(reason) = mismatch.as_deref() {
            report["reason"] = reason.into();
            let dynamic_selected = select::dynamic_dev_selection(&config.minimum_os);
            let links = emit_links(&dynamic_selected);
            write_host_headers(&work_dir, &dynamic_selected, links, true)?;
            let (sdk, swift_triple, clock_o) = compile_clock(&work_dir, &config.minimum_os, false)?;
            let stage = package::private_stage(&templates, ".stage-dev-")?;
            let staged = stage.path().join(".dynamic-template");
            let stage_app = staged.join("ExactDevHost.template.app");
            let stage_macos = stage_app.join("Contents/MacOS");
            fs::create_dir_all(&stage_macos).map_err(|e| e.to_string())?;
            let stage_exec = stage_macos.join("ExactDevHost");
            let mut args = swift_driver(&swift_triple, &sdk);
            args.extend(swift_imports(&work_dir));
            args.extend(development_flags());
            args.extend(strings(&["-D", "CAPTURED_SHOWN"]));
            args.extend(frameworks(&dynamic_selected));
            args.extend(
                host_sources(&dynamic_selected, &work_dir, false)
                    .iter()
                    .map(|p| p.display().to_string()),
            );
            args.push(clock_o.display().to_string());
            args.push(archive.display().to_string());
            args.extend(strings(&["-o", stage_exec.to_str().unwrap()]));
            run_swift(&args, &work_dir).map_err(|e| format!("compile macOS dev host: {e:?}"))?;

            compatibility::seal(&staged, &stage_exec, &manifest)?;
            publish::publish(stage, &[(&staged, &templates)]).map_err(|e| e.to_string())?;
        }
        if let Some((key, _)) = snapshot(&host_key) {
            let _ = fs::write(current.join(".validated"), key);
        }
        (manifest, mismatch)
    };
    report["manifest"] = manifest;

    let (stage, candidate_bundle) = match provisional {
        Some(result) if mismatch.is_none() => result?,
        _ => prepare()?,
    };
    let executable = "Contents/MacOS/ExactDevHost";
    let executable_bytes = fs::metadata(candidate_bundle.join(executable))
        .map_err(|e| e.to_string())?
        .len();
    let bundle_bytes = directory_bytes(&candidate_bundle).map_err(|e| e.to_string())?;
    let action = if mismatch.is_none() {
        "reused"
    } else {
        "rebuilt"
    };
    let record = compatibility::record(stage.path(), report, action, &compiled.plan_digest)?;
    publish::publish(
        stage,
        &[(&candidate_bundle, cache_dir), (&record, cache_dir)],
    )
    .map_err(|e| e.to_string())?;
    drop(lock);
    let host_exec = target_bundle.join(executable);
    Ok(MacosProduct {
        bundle: target_bundle,
        executable: host_exec,
        identifier: config.bundle_id,
        catalogue: "rust-vectors-admission-images".to_owned(),
        piece: "inputs".to_owned(),
        no_std: false,
        signed: true,
        hardened_runtime: false,
        entitlements_path: None,
        dsym_archive: None,
        executable_bytes,
        bundle_bytes,
        plan_digest: compiled.plan_digest,
    })
}

/// Build or reuse a cached stampable dynamic-core macOS dev host (`LLP 1252` D1.3, `LLP 1258.002` D2),
/// then stamp `plan.bin`, `vectors.bin`, `font-stacks.json`, and `assets/` atomically into
/// `<cache_dir>/ExactDevHost.app`.
pub fn build_or_stamp_dev_host(app_dir: &Path, cache_dir: &Path) -> Result<MacosProduct, String> {
    build_or_stamp_dev_host_generation(app_dir, cache_dir, None)
}

/// Expose the underlying Cargo command line for unit tests verifying single-archive selection.
pub fn preview_recipe_args(
    plan: &Plan,
    config: &MacosAppConfig,
    release: bool,
) -> Result<(SelectedPlan, Vec<String>), String> {
    let selected = select_for_plan(plan, config, release);
    let args = core_archive_recipe("out", &selected.archive_plan, Some("links.rs"))
        .map_err(|e| format!("{e:?}"))?;
    Ok((selected, args))
}
