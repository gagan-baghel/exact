//! Release distribution, setup, offline symbolication, and exact2 migration CLI handlers
//! (`LLP 1209.002` D1–D3, `LLP 1209.004` D1–D2, `LLP 1209.008` D1/D4).

#[cfg(windows)]
use exact_android_tool::windows_host as android;
mod expressions;
#[path = "sets.rs"]
mod sets;
#[path = "store.rs"]
mod store;
pub use store::publish;

use super::check_admit::{self as admit, check_source_fix, source_finding};
use exact_apple_stamp::classify::{classify_with_manifest, ClassifyRequest, DevelopmentHost};
use exact_apple_stamp::host_manifest::{HostPackManifest, HostPartPin, HOST_MANIFEST_REL_PATH};
use exact_apple_stamp::plist::BundleOverrides;
use exact_apple_stamp::stamp::{
    assemble, ArchiveBundle, LinkModules, PrepareSigner, StampRequest, Tools,
};
use exact_apple_stamp::{SdkTarget, StepEvent};
use exact_apple_tool::build::module_pack;
use exact_apple_tool::sign;
use exact_delivery::{check_beta_ota_evolution, symbolicate as resolve_fault, EvolutionManifest};
use exact_diag::{ids, Applicability, Diagnostic, Fix};
use exact_op::{Outcome, Request};
use exact_toolchain_api::{
    plan_host_target, DistributionProfile, HostBuildMode, HostEnvironment, ReleasePlatform, Target,
    BETA_OS_SUPPORT_POLICY, STABILITY_INVENTORY, TARGET,
};
use serde_json::json;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

// Setup must also work in the clean toolchain without launching developer tools.
fn has_macos_sdk(developer: &Path) -> bool {
    let sdk = "Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk";
    developer.join(sdk).is_dir() || developer.join("Contents/Developer").join(sdk).is_dir()
}

const XCODE: &str = "/Applications/Xcode.app";
const XCODE_SELECT_LINK: &str = "/var/db/xcode_select_link";

/// What chose the developer directory. A non-empty `DEVELOPER_DIR` overrides
/// the `xcode-select` choice, as it does for `xcrun`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeveloperSource {
    Environment,
    XcodeSelect,
    Default,
}

fn developer_dir() -> (PathBuf, DeveloperSource) {
    select_developer_dir(
        std::env::var_os("DEVELOPER_DIR"),
        Path::new(XCODE_SELECT_LINK),
    )
}

fn select_developer_dir(
    variable: Option<std::ffi::OsString>,
    link: &Path,
) -> (PathBuf, DeveloperSource) {
    match variable.filter(|dir| !dir.is_empty()) {
        Some(dir) => (dir.into(), DeveloperSource::Environment),
        None if link.is_symlink() => (link.into(), DeveloperSource::XcodeSelect),
        None => (XCODE.into(), DeveloperSource::Default),
    }
}

/// Names the xcode-select link by its target, as `xcode-select -p` does.
fn shown_developer_dir(dir: PathBuf, source: DeveloperSource) -> PathBuf {
    match source {
        DeveloperSource::XcodeSelect => std::fs::read_link(&dir).unwrap_or(dir),
        _ => dir,
    }
}

/// Explains a missing macOS SDK on an Apple silicon Mac by the directory that
/// was checked and what selected it. Setup prints it on one line, so the
/// directory is quoted with its control characters escaped.
fn xcode_selection_reason(dir: &Path, source: DeveloperSource, xcode_ready: bool) -> String {
    let found = match source {
        DeveloperSource::Environment => format!("DEVELOPER_DIR selects {dir:?}"),
        DeveloperSource::XcodeSelect => format!("xcode-select selects {dir:?}"),
        DeveloperSource::Default => format!("none is selected and {dir:?} has no macOS SDK"),
    };
    let fix = match (source, xcode_ready) {
        (DeveloperSource::Environment, true) => {
            format!("Set DEVELOPER_DIR={XCODE}/Contents/Developer.")
        }
        (DeveloperSource::Environment, false) => "Install Xcode if this Mac has none, then set DEVELOPER_DIR=<Xcode.app>/Contents/Developer.".to_owned(),
        (_, true) => format!(
            "Run with DEVELOPER_DIR={XCODE}/Contents/Developer, or select Xcode for every process with sudo xcode-select -s {XCODE}."
        ),
        (_, false) => "Install Xcode if this Mac has none, then run with DEVELOPER_DIR=<Xcode.app>/Contents/Developer or select it with sudo xcode-select -s <Xcode.app>.".to_owned(),
    };
    format!("macOS builds need an Xcode developer directory with the macOS SDK, but {found}. {fix}")
}

/// The matrix gives every host that cannot build macOS one refusal. On an
/// Apple silicon Mac the cause is the developer directory, so name it.
fn xcode_not_selected(refusal: exact_toolchain_api::Refusal) -> exact_toolchain_api::Refusal {
    if TARGET != Target::MacArm64.tag() || refusal.code != "setup.macos-requires-xcode" {
        return refusal;
    }
    let (dir, source) = developer_dir();
    let shown = shown_developer_dir(dir, source);
    let reason = xcode_selection_reason(&shown, source, has_macos_sdk(Path::new(XCODE)));
    exact_toolchain_api::Refusal::new("setup.xcode-not-selected", reason)
}

fn detect_host_env(target: ReleasePlatform) -> HostEnvironment {
    let has_xcode = cfg!(target_os = "macos")
        && match target {
            ReleasePlatform::Macos => has_macos_sdk(&developer_dir().0),
            ReleasePlatform::Ios => Path::new(XCODE).exists(),
            _ => false,
        };
    let has_android_sdk = target == ReleasePlatform::Android
        && exact_toolchain_api::android_sdk::root().is_some_and(|root| {
            exact_toolchain_api::android_sdk::resolve_platform_jar(&root, true).is_ok()
        });
    let has_remote_ios_host = std::env::var_os("EXACT_REMOTE_IOS_HOST").is_some();
    HostEnvironment {
        has_xcode,
        has_android_sdk,
        has_remote_ios_host,
        game_module: false,
    }
}

fn current_target() -> Target {
    Target::parse(TARGET).unwrap_or(Target::MacArm64)
}

/// Keep the platform refusal distinct from a missing build tool. Installed
/// Android builders supply prebuilt libraries and need no local Rust toolchain.
fn plan_host(
    platform: ReleasePlatform,
    stage: Option<&Path>,
) -> exact_toolchain_api::Result<HostBuildMode> {
    let mode = plan_host_target(current_target(), platform, detect_host_env(platform))
        .map_err(xcode_not_selected)?;
    if platform == ReleasePlatform::Android {
        let from_source = stage.is_none() && std::env::var_os("EXACT_TOOLCHAIN_ROOT").is_none();
        let unavailable =
            |why| exact_toolchain_api::Refusal::new("setup.missing-android-prerequisite", why);
        exact_android_tool::hybrid_preflight(from_source).map_err(unavailable)?;
        if let Some(dir) = stage {
            exact_android_tool::check_stage(dir).map_err(unavailable)?;
        } else if cfg!(windows) && !from_source {
            return Err(unavailable("Use exact build android --host-pack STAGE with trusted staged inputs or build a static app from a Windows source checkout.".into()));
        }
    }
    Ok(mode)
}

fn host_unavailable(refusal: exact_toolchain_api::Refusal) -> Outcome {
    Outcome::refused(vec![Diagnostic::new(
        ids::BUILD_HOST_UNAVAILABLE,
        refusal.reason,
    )
    .actual(refusal.code)
    .fix(Fix::command(
        "Check build prerequisites on this host",
        Applicability::PossiblyWrong,
        ["exact", "setup", "--check", "--json"],
    ))])
}

/// `exact setup [--check]`: verifies developer host triple and Web/iOS/Android build readiness.
pub fn setup(request: &Request) -> Outcome {
    let host = current_target();
    let mut targets = serde_json::Map::new();
    let mut lines = vec![format!("setup ({})", host.tag())];
    for (name, platform) in [
        ("web", ReleasePlatform::Web),
        ("ios", ReleasePlatform::Ios),
        ("macos", ReleasePlatform::Macos),
        ("linux", ReleasePlatform::Linux),
        ("android", ReleasePlatform::Android),
    ] {
        let readiness = plan_host(platform, None)
            .map_err(|e| e.reason)
            .and_then(|mode| {
                if platform == ReleasePlatform::Linux {
                    use exact_linux_api::Provider::*;
                    for kind in [Plain, Local, Reads] {
                        super::linux::probe(kind)?;
                    }
                }
                Ok(mode)
            });
        let row = match readiness {
            Ok(mode) => {
                let mode = json!(mode);
                let tag = mode
                    .as_str()
                    .expect("host build modes serialize as strings");
                lines.push(format!("  {name} ready ({tag})"));
                json!({ "ready": true, "mode": mode, "remedy": null })
            }
            Err(reason) => {
                lines.push(format!("  {name} unavailable — {reason}"));
                json!({ "ready": false, "mode": null, "remedy": reason })
            }
        };
        targets.insert(name.to_owned(), row);
    }
    Outcome::new(
        json!({ "host": host.tag(), "check_only": request.flag("check"), "scope": "host-prerequisites", "targets": targets }),
        lines.join("\n"),
    )
}

/// Emits one structured NDJSON build-step progress event on `stderr` (`LLP 1172.010` E5, `LLP 1242` D6).
fn emit_step_event(event: &StepEvent) {
    if let Ok(line) = serde_json::to_string(event) {
        let mut err = std::io::stderr().lock();
        let _ = writeln!(err, "{line}");
        let _ = err.flush();
    }
}

/// Refusal emitted when code signing is requested on a host without Apple `/usr/bin/codesign`.
pub fn signing_unavailable(host_tag: &str) -> Diagnostic {
    signing_refusal(format!(
        "Apple codesign is unavailable on `{host_tag}`; pass `--unsigned` to emit an unsigned .app bundle and entitlements.plist"
    ))
}

fn signing_refusal(message: String) -> Diagnostic {
    Diagnostic::new(ids::BUILD_SIGNING_UNAVAILABLE, message)
        .lost("No iOS app bundle was produced.")
        .fix(Fix::command(
            "Stamp an unsigned development .app bundle",
            Applicability::PossiblyWrong,
            ["exact", "build", "ios", "--unsigned"],
        ))
}

fn host_pin(core: &exact_toolchain::Manifest, part: &str) -> Option<HostPartPin> {
    core.parts.get(part).map(|p| HostPartPin {
        part: part.into(),
        sha256: p.sha256.clone(),
        archive_bytes: p.archive_bytes,
    })
}

fn load_host_metadata_for_plan(
    request: &Request,
    sdk: SdkTarget,
) -> Result<(HostPackManifest, Option<HostPartPin>), String> {
    if let Some(dir) = request.string("host-pack") {
        if request.flag("plan") {
            let (root, commit, pin) = resolve_host_pack_for_stamp(request, sdk)?;
            let unpinned = request.flag("allow-unpinned-host-pack");
            let host = HostPackManifest::load_and_verify(&root, commit.as_deref(), unpinned, sdk)
                .map_err(|e| e.to_string())?;
            host.stage_resources(None).map_err(|e| e.to_string())?;
            return Ok((host.manifest, pin));
        }
        let path = request.cwd.join(dir).join(HOST_MANIFEST_REL_PATH);
        let manifest = HostPackManifest::load_metadata_only(&path).map_err(|e| e.to_string())?;
        return Ok((manifest, None));
    }
    let Some(root) = std::env::var_os("EXACT_TOOLCHAIN_ROOT").map(PathBuf::from) else {
        return Ok((HostPackManifest::default_for(sdk), None));
    };
    let core = exact_toolchain::manifest(&root).map_err(|e| e.to_string())?;
    let part = sdk.part_name();
    let pin = host_pin(&core, part);
    let embedded = root.join(format!("share/host-manifests/{part}.json"));
    let cached = root
        .parent()
        .zip(pin.as_ref())
        .map(|(cache, p)| cache.join(&p.sha256).join(HOST_MANIFEST_REL_PATH));
    for path in [Some(embedded), cached].into_iter().flatten() {
        if path.is_file() {
            let m = HostPackManifest::load_metadata_only(&path).map_err(|e| e.to_string())?;
            return Ok((m, pin));
        }
    }
    Ok((HostPackManifest::default_for(sdk), pin))
}

fn resolve_host_pack_for_stamp(
    request: &Request,
    sdk: SdkTarget,
) -> Result<(PathBuf, Option<String>, Option<HostPartPin>), String> {
    if let Some(dir) = request.string("host-pack") {
        let core_commit = std::env::var_os("EXACT_TOOLCHAIN_ROOT")
            .map(PathBuf::from)
            .map(|root| exact_toolchain::manifest(&root).map(|m| m.commit))
            .transpose()
            .map_err(|e| e.to_string())?;
        return Ok((request.cwd.join(dir), core_commit, None));
    }
    let Some(root) = std::env::var_os("EXACT_TOOLCHAIN_ROOT").map(PathBuf::from) else {
        return Err(
            "no `--host-pack <dir>` supplied and no packed toolchain in `EXACT_TOOLCHAIN_ROOT`"
                .into(),
        );
    };
    let core = exact_toolchain::manifest(&root).map_err(|e| e.to_string())?;
    let usage = match sdk {
        SdkTarget::Device => exact_toolchain::Use::IosDeviceStamp,
        SdkTarget::Simulator => exact_toolchain::Use::IosSimStamp,
    };
    let part_name = sdk.part_name();
    emit_step_event(&StepEvent::start("fetch-host"));
    let t = Instant::now();
    let installed = exact_toolchain::install_core_parts(&root, &core, usage, &request.cwd)
        .map_err(|e| e.to_string())?;
    let entry = installed
        .get(part_name)
        .ok_or_else(|| format!("toolchain did not install `{part_name}`"))?;
    let status = if entry.fetched_bytes > 0 {
        "rebuilt"
    } else {
        "reused"
    };
    emit_step_event(&StepEvent::done(
        "fetch-host",
        status,
        t.elapsed().as_millis() as u64,
    ));
    let pin = host_pin(&core, part_name);
    Ok((entry.directory.clone(), Some(core.commit), pin))
}

fn build_ios(request: &Request, profile: DistributionProfile, release: bool) -> Outcome {
    let planning = release || request.flag("plan");
    let refuse = |message: String, fix: &str, argv: &[&str]| {
        let lost = if planning {
            "No iOS build plan or bundle was produced."
        } else {
            "No iOS development bundle was stamped."
        };
        Outcome::refused(vec![Diagnostic::new(ids::BUILD_STAMP_REFUSED, message)
            .lost(lost)
            .fix(Fix::command(fix, Applicability::None, argv.iter().copied()))])
    };
    let help = ["exact", "help", "build"];
    let plan = ["exact", "build", "ios", "--plan", "--json"];
    let sdk = match SdkTarget::parse(request.string("sdk").unwrap_or("device")) {
        Ok(s) => s,
        Err(e) => return refuse(e.message, "Use --sdk device or --sdk simulator", &help),
    };
    let unsigned = request.flag("unsigned");
    let device_signing = request.string("sign-identity").is_some();
    if device_signing && !cfg!(target_os = "macos") {
        return Outcome::refused(vec![signing_unavailable(current_target().tag())]);
    }
    if sdk == SdkTarget::Device && !planning && !unsigned && !device_signing {
        return Outcome::refused(vec![signing_refusal(
            "Use --sign-identity and --provisioning-profile for local development on macOS or pass --unsigned and sign externally.".into(),
        )]);
    }
    let allow_unpinned = request.flag("allow-unpinned-host-pack");
    let host_target = current_target();
    let env = detect_host_env(ReleasePlatform::Ios);

    let pack_help = "Check --host-pack <dir> or use a packed toolchain";
    let dev_pack = match (!release)
        .then(|| load_host_metadata_for_plan(request, sdk))
        .transpose()
    {
        Ok(v) => v,
        Err(e) => return refuse(e, pack_help, &help),
    };

    let (classification, manifest) = match classify_with_manifest(&ClassifyRequest {
        app_dir: &request.cwd,
        overrides: BundleOverrides {
            bundle_id: request.string("bundle-id"),
            version: request.string("version"),
            build_number: request.string("build-number"),
        },
        sdk,
        host_target,
        host_env: env,
        development_host: dev_pack.as_ref().map(|(manifest, pin)| DevelopmentHost {
            manifest,
            part_pin: pin.as_ref(),
        }),
    }) {
        Ok(c) => c,
        Err(e) if e.code == "stamp.compile-failed" => {
            return contract::module_findings(&request.cwd, "ios")
                .map_or_else(|| source_finding("ios", e.message), Outcome::refused);
        }
        Err(e) => return refuse(e.message, "Inspect app.contract and app.json", &plan),
    };

    if let Err(finding) = exact_apple_tool::build::check_worlds(&request.cwd, &manifest.json) {
        return Outcome::refused(vec![finding]);
    }

    let module_link = classification.module_link
        && matches!(
            profile,
            DistributionProfile::AppDrop | DistributionProfile::Direct
        );
    let archive = sdk == SdkTarget::Device && profile == DistributionProfile::AppDrop;
    if planning {
        let flavor = classification.flavor;
        let mut summary = if module_link {
            format!(
                "build ios --plan ({}): link the app with the installed module SDK and Xcode",
                sdk.as_str()
            )
        } else if let Some(host) = classification
            .host
            .as_ref()
            .filter(|_| classification.stampable)
        {
            format!(
                "build ios --plan ({}, {}): stampable onto {}",
                flavor.as_str(),
                sdk.as_str(),
                host.host_id
            )
        } else {
            format!(
                "build ios --plan ({}, {}): native binary required ({} blocker(s))",
                flavor.as_str(),
                sdk.as_str(),
                classification.native_reasons.len()
            )
        };
        for reason in &classification.native_reasons {
            if (reason.kind == "svg_bake_refused"
                && reason.detail.contains(exact_vector::lower::SERIES_HINT))
                || (matches!(
                    reason.kind.as_str(),
                    "core_engine_unsupported" | "uikit_style_unsupported"
                ) && reason.detail.contains(contract::percentages::HINT))
            {
                summary.push('\n');
                summary.push_str(&reason.detail);
            }
        }
        return Outcome::new(
            json!({
                "target": "ios",
                "release": release,
                "flavor": flavor.as_str(),
                "sdk": sdk.as_str(),
                "profile": profile.as_str(),
                "build_mode": classification.build_mode,
                "permits_native_code_ota": profile.permits_native_code_ota(),
                "distributable": false,
                "stampable": classification.stampable,
                "module_link": module_link,
                "plan_digest": classification.plan_digest,
                "host": classification.host,
                "native_reasons": classification.native_reasons,
                "grants": classification.grants,
                "entitlements": classification.entitlements,
                "privacy_manifest": classification.privacy_manifest,
                "symbol_archive": classification.symbol_archive,
            }),
            summary,
        );
    }

    if !classification.stampable && !module_link {
        let detail = classification
            .native_reasons
            .iter()
            .map(|r| format!("{}: {}", r.kind, r.detail))
            .collect::<Vec<_>>()
            .join("; ");
        return refuse(
            format!("app is not stampable onto prebuilt iOS development host: {detail}"),
            "Inspect structured blockers with --plan --json",
            &plan,
        );
    }

    if (module_link || archive) && !cfg!(target_os = "macos") {
        return Outcome::refused(vec![Diagnostic::new(
            ids::BUILD_HOST_UNAVAILABLE,
            "Local iOS links and AppDrop device archives require macOS with Xcode.",
        )]);
    }

    let (host_pack_dir, expected_commit, resolved_pin) =
        match resolve_host_pack_for_stamp(request, sdk) {
            Ok(v) => v,
            Err(e) => return refuse(e, pack_help, &help),
        };

    let destination = if device_signing {
        "device-signed"
    } else {
        sdk.as_str()
    };
    let out_dir = request
        .string("out")
        .map(|p| request.cwd.join(p))
        .unwrap_or_else(|| request.cwd.join(".exact/build/ios").join(destination));
    let prepare = |entitlements: &_| {
        sign::prepare(
            request,
            sdk,
            module_link,
            &out_dir,
            entitlements,
            exact_toolchain::payload::unsigned_ios_file,
            #[cfg(not(test))]
            sign::development_driver,
            #[cfg(test)]
            tests::development_driver(&request.cwd),
        )
    };
    let stamped = match assemble(
        &StampRequest {
            app_dir: &request.cwd,
            host_pack_dir: &host_pack_dir,
            out_dir: &out_dir,
            sdk,
            host_target,
            host_env: env,
            expected_commit: expected_commit.as_deref(),
            allow_unpinned_host_pack: allow_unpinned,
            bundle_id_override: request.string("bundle-id"),
            version_override: request.string("version"),
            build_number_override: request.string("build-number"),
            part_pin: resolved_pin.as_ref(),
        },
        |ev| emit_step_event(&ev),
        Tools {
            link: module_link.then_some(&module_pack::link as &LinkModules),
            prepare_signer: (!unsigned).then_some(&prepare as &PrepareSigner),
            archive: archive.then_some(&module_pack::archive as &ArchiveBundle),
        },
    ) {
        Err(e) if e.code == "stamp.signing" => {
            return Outcome::refused(vec![signing_refusal(e.to_string())])
        }
        Ok(res) => res,
        Err(e) => {
            return refuse(
                e.to_string(),
                "Inspect host pack and app plan with --plan --json",
                &plan,
            )
        }
    };

    let signed = stamped.product.signed;
    Outcome::new(
        json!({
            "target": "ios",
            "release": false,
            "flavor": "development",
            "sdk": sdk.as_str(),
            "profile": profile.as_str(),
            "build_mode": if module_link {"local-xcode"}else{"local-stamp"},
            "permits_native_code_ota": profile.permits_native_code_ota(),
            "distributable": false,
            "stampable": stamped.classification.stampable,
            "module_link": module_link,
            "ipa": stamped.product.ipa,
            "plan_digest": stamped.classification.plan_digest,
            "host": stamped.classification.host,
            "native_reasons": [],
            "grants": stamped.classification.grants,
            "entitlements": stamped.classification.entitlements,
            "privacy_manifest": stamped.classification.privacy_manifest,
            "symbol_archive": stamped.classification.symbol_archive,
            "signed": signed,
            "unpinned_host_pack": stamped.product.unpinned_host_pack,
            "bundle": stamped.bundle_path.display().to_string(),
            "entitlements_path": stamped.entitlements_path.display().to_string(),
            "cohort_path": stamped.cohort_path.display().to_string(),
            "product_path": stamped.product_path.display().to_string(),
            "build_record_path": stamped.build_record_path.display().to_string(),
            "steps": stamped.build_record.steps,
        }),
        format!(
            "build ios ({}, {}): {} {}",
            sdk.as_str(),
            if signed { "signed" } else { "unsigned" },
            if module_link { "linked" } else { "stamped" },
            stamped
                .product
                .ipa
                .as_ref()
                .unwrap_or(&stamped.bundle_path)
                .display()
        ),
    )
}

fn profile_refusal(raw: &str, refusal: exact_toolchain_api::Refusal) -> Outcome {
    let finding = Diagnostic::new(ids::CLI_ARGUMENT_MALFORMED, refusal.reason).actual(raw);
    Outcome::refused(vec![finding])
}

/// `exact build [host] [--release] [--plan] [--unsigned] ...`: classifies or builds a target artifact.
pub fn build(request: &Request) -> Outcome {
    let Some(warning) = super::check::build_grant_warning(request) else {
        return build_target(request);
    };
    if request.flag("strict") {
        return Outcome::refused(vec![warning]);
    }
    let mut outcome = build_target(request);
    outcome.findings.push(warning);
    outcome
}

fn build_target(request: &Request) -> Outcome {
    if let Err(reason) = sign::check_inputs(request) {
        return usage(reason);
    }
    let host_str = request.host.unwrap_or("web");
    if request.flag("link-resources")
        && (host_str != "android" || request.string("host-pack").is_none())
    {
        return usage("--link-resources requires android --host-pack STAGE.");
    }
    if contract::Manifest::declares_data_actor(&request.cwd) {
        let mut target = request.clone();
        target.host = Some(host_str);
        let checked = super::check::check_source(&target, "app.contract", false, None);
        if exact_op::Verdict::of(&checked.findings, request.flag("strict"))
            != exact_op::Verdict::Pass
        {
            return Outcome::refused(checked.findings);
        }
        if host_str == "ios" {
            let mut result = exact_apple_tool::build::actor::link(request)
                .unwrap_or_else(exact_apple_tool::Failure::outcome);
            result.findings.extend(checked.findings);
            return result;
        }
    }
    let platform = match host_str {
        "web" => ReleasePlatform::Web,
        "ios" => ReleasePlatform::Ios,
        "android" => ReleasePlatform::Android,
        "macos" => ReleasePlatform::Macos,
        "windows" => ReleasePlatform::Windows,
        "linux" => return super::linux::build(request),
        other => {
            return Outcome::refused(vec![Diagnostic::new(
                ids::CLI_HOST_UNSUPPORTED,
                format!("unsupported build target `{other}`"),
            )]);
        }
    };
    let profile_raw = request.string("profile").unwrap_or("direct");
    let profile = match DistributionProfile::parse(profile_raw) {
        Ok(p) => p,
        Err(refusal) => return profile_refusal(profile_raw, refusal),
    };
    let release = request.flag("release");
    let dmg = request.flag("dmg");
    let sign_identity = request
        .string("sign-identity")
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if (dmg || request.string("notary-profile").is_some() || request.flag("export-host-pack"))
        && platform != ReleasePlatform::Macos
    {
        return Outcome::refused(vec![Diagnostic::new(
            ids::CLI_HOST_UNSUPPORTED,
            "`--dmg`, `--notary-profile` and `--export-host-pack` require host `macos`",
        )
        .lost("No build was started.")
        .expected("`exact build macos --release [--dmg] [--sign-identity <identity>]`")]);
    }
    if request.string("store-input").is_some() || request.string("expect").is_some() {
        if platform == ReleasePlatform::Android && request.string("host-pack").is_some() {
            return usage("Android store exports do not accept --host-pack.");
        }
        return store::export(request, platform, profile);
    }
    if platform == ReleasePlatform::Web {
        return build_web(request, profile, release);
    }
    if platform == ReleasePlatform::Macos {
        return build_macos(request, profile, release, dmg, sign_identity);
    }
    if platform == ReleasePlatform::Windows {
        return usage("No Windows packager is available in this toolchain.");
    }
    build_mobile(request, platform, profile, release)
}

fn usage(message: impl Into<String>) -> Outcome {
    Outcome::refused(vec![Diagnostic::new(ids::CLI_UNEXPECTED_ARGUMENT, message)
        .lost("No build was started.")
        .fix(super::help::step("build", "Inspect build options"))])
}

fn build_mobile(
    request: &Request,
    platform: ReleasePlatform,
    profile: DistributionProfile,
    release: bool,
) -> Outcome {
    let ios = platform == ReleasePlatform::Ios;
    let app_drop = profile == DistributionProfile::AppDrop
        && (!ios
            || SdkTarget::parse(request.string("sdk").unwrap_or("device")).ok()
                == Some(SdkTarget::Device));
    if (ios && profile == DistributionProfile::Play)
        || (!ios && profile == DistributionProfile::AppStore)
        || (!release && profile != DistributionProfile::Direct && !app_drop)
    {
        return usage("Use app-store for an iOS release, play for an Android release, direct for development, or app-drop for device IPAs and Android APKs.");
    }
    if ios && release && request.string("sdk").is_some_and(|sdk| sdk != "device") {
        return usage("An iOS release requires --sdk device.");
    }
    let stage = if let Some(dir) = request.string("host-pack").filter(|_| !ios) {
        if !cfg!(windows) || release || profile != DistributionProfile::Direct {
            return usage("Use an Android host pack only for a Windows development build with the direct profile.");
        }
        if let Err(reason) = exact_android_tool::check_plain_app(&request.cwd) {
            return usage(reason);
        }
        Some(request.cwd.join(dir))
    } else {
        None
    };
    if !ios
        && (request.flag("unsigned")
            || request.flag("allow-unpinned-host-pack")
            || ["sdk", "bundle-id", "version", "build-number"]
                .iter()
                .any(|arg| request.string(arg).is_some()))
    {
        return usage("Android plans do not accept Apple SDK, stamp or bundle options.");
    }
    if ios && !release {
        return build_ios(request, profile, false);
    }
    if !ios && !request.flag("plan") && !request.cwd.join("app.contract").is_file() {
        if let Err(e) = plan_host(platform, stage.as_deref()) {
            return host_unavailable(e);
        }
    }
    let mut check = super::check::check_source(request, "app.contract", false, None);
    if !ios && request.cwd.join("delivery.json").is_file() {
        check.findings.push(
            Diagnostic::new(
                ids::CHECK_WARNING,
                "The Android hybrid builder omits delivery.json, so this build cannot receive signed updates. See toolchain/guides/app.md.",
            )
            .actual("delivery.json"),
        );
    }
    if exact_op::Verdict::of(&check.findings, request.flag("strict")) != exact_op::Verdict::Pass {
        return Outcome::refused(check.findings);
    }
    let mut outcome = if ios {
        build_ios(request, profile, true)
    } else {
        if let Err(message) = contract::Manifest::read(&request.cwd) {
            return source_finding("android", message);
        }
        Outcome::new(
            json!({
                "target":"android","profile":profile.as_str(),"release":release,
                "permits_native_code_ota":profile.permits_native_code_ota(),
                "distributable":false, "privacy_manifest":null, "symbol_archive":null,
            }),
            String::new(),
        )
    };
    if !outcome.findings.is_empty() {
        return outcome;
    }
    let format = if ios {
        "ipa"
    } else if profile == DistributionProfile::Play {
        "aab"
    } else {
        "apk"
    };
    let host = request.host.unwrap();
    let local_apk = !ios && (profile == DistributionProfile::Direct || app_drop);
    let plan = request.flag("plan");
    let mut blockers = Vec::new();
    let mode = plan_host(platform, stage.as_deref());
    let mut root = stage;
    #[cfg(windows)]
    if local_apk && mode.is_ok() {
        if release || profile != DistributionProfile::Direct {
            blockers.push("Windows source builds require the direct development profile.".into());
        } else if plan && (root.is_none() || request.flag("link-resources")) {
            if let Err(reason) = android::compile(&request.cwd, root.as_deref(), true) {
                blockers.push(reason);
            }
        }
    }
    if !local_apk {
        let missing = match (platform, profile) {
            (ReleasePlatform::Ios, DistributionProfile::AppStore) => "Supply a prepared device archive with --store-input and its approved digest with --expect.",
            (ReleasePlatform::Ios, DistributionProfile::AppDrop) => "An iOS release requires a per-app catalogue link. Check preview support with exact build ios --profile app-drop --plan --json. If a native binary is required, follow the ios-payload and appdrop steps in toolchain/guides/store.md on a Mac.",
            (ReleasePlatform::Ios, _) => "Building an iOS release from source for this profile requires a per-app catalogue link.",
            (_, DistributionProfile::Play) => "Supply a Play module with --store-input and --expect.",
            _ => "The Android APK packager is unavailable.",
        };
        blockers.push(missing.to_owned());
    } else if !cfg!(windows) && (plan || mode.is_ok()) {
        match installed_builder(request, exact_toolchain::Use::AndroidBuild) {
            Ok(Some(dir)) if !dir.join("android/hybrid/build.sh").is_file() => {
                blockers.push("The Android builder is missing from this toolchain.".into())
            }
            Ok(dir) => root = dir,
            Err(message) => blockers.push(message),
        }
    }
    let mode = match mode {
        Ok(mode) => Some(mode),
        Err(error) if local_apk && !plan => return host_unavailable(error),
        Err(error) => {
            blockers.push(error.reason);
            None
        }
    };
    if !plan && blockers.is_empty() {
        return build_android(request, root, release, profile, json!(mode), check.findings)
            .unwrap_or_else(|message| {
                Outcome::refused(vec![Diagnostic::new(ids::BUILD_ANDROID_REFUSED, message)
                    .lost("No new Android APK was published.")
                    .fix(Fix::command(
                        "Retry after resolving the build errors",
                        Applicability::None,
                        request.argv.clone(),
                    ))])
            });
    }
    if !plan {
        let missing = &blockers[0];
        let mut fix = vec!["exact", "build", host, "--plan", "--json"];
        if release {
            fix.extend(["--release", "--profile", profile.as_str()]);
        }
        let id = if ios && profile != DistributionProfile::AppStore {
            ids::BUILD_RELEASE_REQUIRES_CATALOGUE_LINK
        } else {
            ids::BUILD_PRODUCER_UNAVAILABLE
        };
        return Outcome::refused(vec![Diagnostic::new(id, missing.clone())
            .lost("No package or symbol archive was produced.")
            .fix(Fix::command(
                "Inspect the build plan",
                Applicability::None,
                fix,
            ))]);
    }
    if blockers.is_empty() {
        outcome.text = "Android local APK builder detected. Signing uses a test key.".into();
        outcome.result["state"] = json!("prepared");
    } else {
        outcome.text = format!(
            "build {host} --plan ({}, {format}): blocked. {}",
            profile.as_str(),
            blockers.join(" ")
        );
        outcome.result["state"] = json!("blocked");
    }
    outcome.result["format"] = json!(format);
    outcome.result["blockers"] = json!(blockers);
    outcome.result["build_mode"] = json!(mode);
    outcome.findings = check.findings;
    outcome
}

// A plan only inspects the pin. The actual build resolves it against the
// origin and cache chosen by the bootstrap, before starting any host tools.
fn installed_builder(
    request: &Request,
    usage: exact_toolchain::Use,
) -> Result<Option<PathBuf>, String> {
    let Some(root) = std::env::var_os("EXACT_TOOLCHAIN_ROOT").map(PathBuf::from) else {
        return Ok((usage == exact_toolchain::Use::AndroidBuild)
            .then(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("..")));
    };
    let core = exact_toolchain::manifest(&root).map_err(|e| e.to_string())?;
    let &[name] = exact_toolchain::parts_for(usage) else {
        return Err("Expected a single native builder part.".into());
    };
    if !core.parts.contains_key(name) {
        if usage == exact_toolchain::Use::AndroidBuild
            && root.join("android/hybrid/build.sh").is_file()
        {
            return Ok(Some(root));
        }
        return Err(format!(
            "This toolchain omits {name}. Select a toolchain release that includes {name}."
        ));
    }
    if request.flag("plan") {
        return Ok(None);
    }
    let mut installed = exact_toolchain::install_core_parts(&root, &core, usage, &request.cwd)
        .map_err(|e| e.to_string())?;
    installed
        .remove(name)
        .map(|part| Some(part.directory))
        .ok_or_else(|| format!("No installed {name} for this toolchain."))
}

fn build_android(
    request: &Request,
    root: Option<PathBuf>,
    release: bool,
    profile: DistributionProfile,
    mode: serde_json::Value,
    findings: Vec<Diagnostic>,
) -> Result<Outcome, String> {
    let app = &request.cwd;
    if !app.join("app.contract").is_file() {
        return Err("Run exact build android in an app directory with app.contract.".into());
    }
    let root = root.as_deref();
    #[cfg(windows)]
    let relink = root.is_none() || request.flag("link-resources");
    #[cfg(windows)]
    let plan = android::compile(app, root, relink)?;
    let out = app.join(request.string("out").unwrap_or(".exact/build/android"));
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let staged = tempfile::tempdir_in(&out).map_err(|e| e.to_string())?;
    let apk = staged.path().join("app.apk");
    #[cfg(windows)]
    {
        let assets = relink
            .then(|| android::stage(app, staged.path(), &plan))
            .transpose()?;
        exact_android_tool::package_hybrid_to(root, app, &apk, Some(&plan), assets.as_deref())?;
    }
    #[cfg(unix)]
    {
        let flavor = if release { "release" } else { "host-dev" };
        let built = std::process::Command::new("sh")
            .current_dir(root.ok_or("Missing Android builder directory")?)
            .arg("android/hybrid/build.sh")
            .arg(app)
            .arg("--out")
            .arg(&apk)
            .args(["--profile", flavor, "--core"])
            .output()
            .map_err(|e| format!("Cannot start the Android builder: {e}"))?;
        if !built.status.success() {
            let diagnostic = String::from_utf8_lossy(&built.stderr);
            // A single module refusal can span every archive in the app.
            if let Some((_, report)) = diagnostic.split_once("exact-android-tool: ") {
                return Err(report.trim_end().into());
            }
            let lines = diagnostic.lines().rev().take(18).collect::<Vec<_>>();
            return Err(format!(
                "Android build failed ({}).\n{}",
                built.status,
                lines.into_iter().rev().collect::<Vec<_>>().join("\n")
            ));
        }
    }
    let bytes = std::fs::read(&apk).map_err(|e| format!("No verified Android APK: {e}"))?;
    if !bytes.starts_with(b"PK\x03\x04") {
        return Err("The Android builder did not return a packaged APK.".into());
    }
    let dest = out.join("app.apk");
    std::fs::rename(&apk, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    let mut result = Outcome::new(
        json!({
            "target": "android", "release": release, "profile": profile.as_str(),
            "build_mode": mode, "bundle": dest, "signing": "local-test",
            "permits_native_code_ota": profile.permits_native_code_ota(),
            "privacy_manifest": null, "symbol_archive": null,
        }),
        format!(
            "Android APK for local testing (test key): {}",
            dest.display()
        ),
    );
    result.findings = findings;
    result.artifacts.push(exact_op::Artifact {
        path: dest.display().to_string(),
        revision: exact_toolchain::digest(&bytes),
        bytes: bytes.len() as u64,
    });
    Ok(result)
}

fn publish_web(options: &exact_static_web::Build, toolchain: &str) -> exact_op::Envelope {
    let recording = exact_static_web::build_record::Recording {
        toolchain,
        previous: None,
        app_source_maps: false,
    };
    // The bundle command reports artifact revisions, never compressed sizes.
    exact_static_web::build_recorded_with_measure(
        options,
        Some(&recording),
        exact_static_web::Measure::RawOnly,
    )
}

fn build_web(request: &Request, profile: DistributionProfile, release: bool) -> Outcome {
    let mode = match plan_host_target(
        current_target(),
        ReleasePlatform::Web,
        HostEnvironment::default(),
    ) {
        Ok(mode) => mode,
        Err(e) => return host_unavailable(e),
    };
    let flavor = if release { "release" } else { "development" };
    let mut result = json!({
        "target": "web",
        "release": release,
        "flavor": flavor,
        "sdk": null,
        "profile": profile.as_str(),
        "build_mode": mode,
        "permits_native_code_ota": profile.permits_native_code_ota(),
        "privacy_manifest": null,
        "symbol_archive": null,
        "bundle": null,
    });
    let profile = profile.as_str();
    if request.flag("plan") {
        return Outcome::new(result, format!("build web ({profile}, plan): ok"));
    }
    let out_dir = request
        .cwd
        .join(request.string("out").unwrap_or(".exact/build/web"));
    let revision = match crate::build_why::revision() {
        Ok(r) => r,
        Err(message) => {
            return Outcome::refused(vec![
                Diagnostic::new(ids::CLI_INTERNAL, message).lost("No web site was published.")
            ]);
        }
    };
    let options = exact_static_web::Build {
        app: request.cwd.clone(),
        out: out_dir,
        development: !release,
        fragment: None,
    };
    let envelope = publish_web(&options, &revision);
    if envelope.verdict != exact_op::Verdict::Pass {
        return Outcome::refused(envelope.findings);
    }
    result["bundle"] = json!(options.out.display().to_string());
    let mut outcome = Outcome::new(
        result,
        format!("build web ({profile}, {flavor}): {}", envelope.text),
    );
    outcome.artifacts = envelope.artifacts;
    outcome.findings = envelope.findings;
    outcome
}

fn macos_build_refusal(cwd: &Path, failure: exact_macos::build::PresentationFailure) -> Outcome {
    let ctx = admit::AdmissionContext {
        plan: &failure.plan,
        map: &failure.map,
        cwd,
        host: "macos",
    };
    let mut out = Outcome::default();
    for r in failure.refusals {
        let ranges = admit::refusal_ranges(&ctx, r.key.as_deref(), &r.sites);
        let finding = admit::host_finding(r.message, r.key, r.guidance, ranges);
        out.findings.push(finding.fix(check_source_fix("macos")));
    }
    out
}

fn build_macos(
    request: &Request,
    profile: DistributionProfile,
    release: bool,
    dmg: bool,
    sign_identity: Option<&str>,
) -> Outcome {
    use exact_macos::build::{self, BuildError};

    let plan_only = request.flag("plan");
    let unsigned = request.flag("unsigned");
    let notary_profile = request.string("notary-profile").map(str::trim);
    let host_pack = request.string("host-pack").map(|dir| request.cwd.join(dir));
    let export_host_pack = request.flag("export-host-pack");
    let malformed = |reason: &str| {
        Outcome::refused(vec![Diagnostic::new(ids::CLI_ARGUMENT_MALFORMED, reason)
            .lost("No macOS release was published.")
            .expected("exact build macos --release [--dmg] [--sign-identity <identity> [--notary-profile <profile>]]")])
    };
    if (dmg || sign_identity.is_some() || notary_profile.is_some()) && !release {
        return malformed("packaging and signing require --release on macOS");
    }
    if request.flag("allow-unpinned-host-pack") || (host_pack.is_some() && export_host_pack) {
        return malformed("choose either --export-host-pack or a matching --host-pack for macOS");
    }
    if (sign_identity.is_some() && unsigned)
        || (request.string("sign-identity").is_some() && matches!(sign_identity, None | Some("-")))
    {
        return malformed("specify a signing identity without --unsigned, or omit --sign-identity for ad hoc signing");
    }
    if notary_profile.is_some()
        && (notary_profile == Some("") || sign_identity.is_none() || profile.as_str() != "direct")
    {
        return malformed(
            "notarization requires --profile direct, --sign-identity and a named Keychain profile",
        );
    }
    let mode = match plan_host(ReleasePlatform::Macos, None) {
        Ok(m) => Some(m),
        Err(_) if plan_only => None,
        Err(e) => return host_unavailable(e),
    };
    let flavor = if release { "release" } else { "development" };
    let builder = if export_host_pack && std::env::var_os("EXACT_TOOLCHAIN_ROOT").is_some() {
        Err("Export a macOS host pack from the source build of this CLI.".into())
    } else if host_pack.is_some() || export_host_pack {
        Ok(host_pack)
    } else {
        installed_builder(request, exact_toolchain::Use::MacosBuild)
            .map(|root| root.map(|dir| dir.join("macos")))
    };
    let mut result = json!({
        "target": "macos",
        "release": release,
        "flavor": flavor,
        "sdk": null,
        "profile": profile.as_str(),
        "build_mode": mode,
        "permits_native_code_ota": profile.permits_native_code_ota(),
        "distributable": false,
        "notarized": false,
        "macos_host_pack": null,
        "privacy_manifest": null,
        "symbol_archive": null,
        "dsym_archive": null,
        "dmg": null,
        "dmg_bytes": null,
        "hardened_runtime": sign_identity.is_some(),
        "signed": null,
        "bundle": null,
    });
    if plan_only {
        if let Some(findings) = contract::module_findings(&request.cwd, "macos") {
            return Outcome::refused(findings);
        }
        let mut blockers = builder.err().into_iter().collect::<Vec<_>>();
        let plan = build::record_signing_plan(&mut result, &request.cwd, unsigned, &mut blockers);
        let instruction = match plan {
            Ok(step) => step,
            Err(reason) => return source_finding("macos", reason),
        };
        let state = if blockers.is_empty() {
            "prepared"
        } else {
            "blocked"
        };
        result["state"] = json!(state);
        result["blockers"] = json!(blockers);
        let mut message = format!("build macos ({}, plan): {state}", profile.as_str());
        for detail in blockers.iter().map(String::as_str).chain(instruction) {
            message.push(' ');
            message.push_str(detail);
        }
        return Outcome::new(result, message);
    }
    if !unsigned && !cfg!(target_os = "macos") {
        return Outcome::refused(vec![signing_unavailable(current_target().tag())]);
    }
    let options = exact_macos::MacosBuildOptions {
        release,
        unsigned,
        out_dir: request.string("out").map(|p| request.cwd.join(p)),
        bundle_id_override: request.string("bundle-id").map(str::to_owned),
        version_override: request.string("version").map(str::to_owned),
        build_number_override: request.string("build-number").map(str::to_owned),
        signing_identity: sign_identity.map(str::to_owned),
    };
    let host_pack = match builder {
        Ok(pack) => pack,
        Err(message) => {
            return Outcome::refused(vec![Diagnostic::new(
                ids::BUILD_PRODUCER_UNAVAILABLE,
                message,
            )])
        }
    };
    let artifacts = exact_macos::package::ReleaseOptions {
        dmg,
        notary_profile,
        host_pack: host_pack.as_deref(),
        export_host_pack,
    };
    let refuse = |id, error: BuildError, fix| {
        Outcome::refused(vec![Diagnostic::new(id, error.to_string()).fix(fix)])
    };
    let (product, packaged) = match build::build_artifacts(&request.cwd, &options, &artifacts) {
        Ok(p) => p,
        Err(e @ BuildError::AppleSignIn) => {
            let args = ["exact", "build", "macos", "--unsigned"]
                .into_iter()
                .chain(release.then_some("--release"));
            let fix = Fix::command(
                "Build for external signing",
                Applicability::PossiblyWrong,
                args,
            );
            return refuse(ids::BUILD_SIGNING_UNAVAILABLE, e, fix);
        }
        Err(BuildError::EntitlementsConflict(path, reason)) => {
            let path = path.strip_prefix(&request.cwd).unwrap_or(&path);
            let error = BuildError::EntitlementsConflict(path.to_owned(), reason);
            let fix = Fix::command(
                "Rebuild after moving the conflicting entries",
                Applicability::None,
                &request.argv,
            );
            return refuse(ids::BUILD_ENTITLEMENTS_CONFLICT, error, fix);
        }
        Err(BuildError::Admission(reason)) => {
            return contract::module_findings(&request.cwd, "macos")
                .map_or_else(|| source_finding("macos", reason), Outcome::refused);
        }
        Err(BuildError::Presentation(failure)) => {
            return macos_build_refusal(&request.cwd, *failure);
        }
        Err(BuildError::Tool(e)) => {
            let id = if e.starts_with(build::HOST_PACK_ERROR) {
                ids::BUILD_PRODUCER_UNAVAILABLE
            } else {
                ids::CLI_INTERNAL
            };
            return Outcome::refused(vec![
                Diagnostic::new(id, e).lost("The macOS build did not complete.")
            ]);
        }
    };
    let summary = artifacts.record(&mut result, &product, packaged.as_ref(), flavor);
    Outcome::new(result, summary)
}

/// Validate a profile and optional recovery pair. Only an explicit preflight
/// may pass while this CLI lacks a signed OTA publisher (LLP 1209.002 D2).
fn policy(request: &Request) -> Outcome {
    let profile_raw = request.string("profile").unwrap_or("app-store");
    let profile = match DistributionProfile::parse(profile_raw) {
        Ok(p) => p,
        Err(refusal) => return profile_refusal(profile_raw, refusal),
    };
    if request.path("recovery").is_some() != request.path("candidate").is_some() {
        return Outcome::refused(vec![Diagnostic::new(
            ids::CLI_MISSING_ARGUMENT,
            "Supply both --recovery and --candidate for update admission.",
        )]);
    }
    let mut verdict = "admitted-no-evolution-check";
    if let (Some(rec_path), Some(cand_path)) = (request.path("recovery"), request.path("candidate"))
    {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Receipt {
            State(EvolutionManifest),
            Native(exact_module_schema::local::Release),
        }
        let read = |p: &Path| read_json::<Receipt>(p).map_err(|e| format!("{}: {e}", p.display()));
        let (rec, cand) = match (read(&rec_path), read(&cand_path)) {
            (Ok(r), Ok(c)) => (r, c),
            (Err(e), _) | (_, Err(e)) => {
                return Outcome::refused(vec![Diagnostic::new(ids::CLI_ARGUMENT_MALFORMED, e)
                    .fix(super::help::step("push", "Show OTA manifest options"))]);
            }
        };
        let check = match (rec, cand) {
            (Receipt::State(a), Receipt::State(b)) => check_beta_ota_evolution(&a, &b)
                .map(|_| "rollback-safe")
                .map_err(|e| format!("{e:?}")),
            (Receipt::Native(linked), Receipt::Native(candidate)) => {
                linked.check(&candidate).map(|_| "native-surface-contained")
            }
            _ => Err("Compare two ExactModules.json records or two evolution manifests.".into()),
        };
        verdict = match check {
            Ok(v) => v,
            Err(refusal) => {
                let mut out = Outcome::new(
                    json!({
                        "profile": profile.as_str(),
                        "admitted": false,
                        "published": false,
                        "verdict": format!("{refusal}"),
                    }),
                    format!("push refused: {refusal}"),
                );
                out.findings.push(
                    Diagnostic::new(
                        ids::PUSH_EVOLUTION_REFUSED,
                        format!("The candidate failed the compatibility check: {refusal}"),
                    )
                    .fix(super::help::step("push", "Show OTA check options")),
                );
                return out;
            }
        };
    }
    if !request.flag("check") {
        return Outcome::refused(vec![Diagnostic::new(
            ids::PUSH_UNAVAILABLE,
            "This CLI cannot publish over-the-air updates. No update was uploaded.",
        )
        .fix(Fix::command(
            "Check the distribution profile locally without publishing",
            Applicability::PossiblyWrong,
            ["exact", "push", "--check", "--profile", profile.as_str()],
        ))]);
    }
    Outcome::new(
        json!({
            "profile": profile.as_str(),
            "admitted": true,
            "published": false,
            "verdict": verdict,
        }),
        format!(
            "Local check ({}) completed with {verdict}. No update was published.",
            profile.as_str()
        ),
    )
}

/// Compare before signing or stage the signed pair locally (LLP 1209.002.000 D3).
pub fn push(request: &Request) -> Outcome {
    let Some(selected) = request.string("ios-build") else {
        return compare(request, None);
    };
    match expressions::Build::load(&request.cwd, selected) {
        Ok(build) => build.receipt(compare(request, Some(&build))),
        Err(error) => {
            expressions::unchecked(refuse(format!("iOS expressions not checked. {error}")))
        }
    }
}

fn refuse(message: String) -> Outcome {
    Outcome::refused(vec![Diagnostic::new(ids::PUSH_UPDATE_REFUSED, message)
        .lost("No update was staged or published.")
        .fix(super::help::step(
            "push",
            "Inspect the check and stage inputs",
        ))])
}

fn compare(request: &Request, ios: Option<&dyn exact_delivery::prepare::PlanCheck>) -> Outcome {
    if request.path("set").is_some()
        || request.flag("publish")
        || request.string("fleet-sha256").is_some()
    {
        return sets::run(request, ios);
    }
    if request.path("bootstrap").is_none()
        && ios.is_none()
        && !request.flag("stage")
        && request.string("expect").is_none()
        && request.string("out").is_none()
    {
        return policy(request);
    }
    if request.string("profile").is_some() {
        return refuse("Use --profile for a policy check without a bootstrap.".into());
    }
    let (Some(bootstrap), Some(recovery), Some(candidate)) = (
        request.path("bootstrap"),
        request.path("recovery"),
        request.path("candidate"),
    ) else {
        return refuse(
            "Supply --bootstrap, --recovery and --candidate for --check or --stage.".into(),
        );
    };
    let (state, stage) = match (
        request.flag("check"),
        request.flag("stage"),
        request.string("expect"),
        request.string("out"),
    ) {
        (true, false, None, None) => ("checked", None),
        (false, true, Some(digest), Some(out)) if !out.trim().is_empty() => {
            ("staged", Some((digest, request.cwd.join(out))))
        }
        _ => return refuse("Use --check alone, or --stage with --expect and --out.".into()),
    };
    let mut plan_decoding = "pending";
    match exact_delivery::prepare::compare_with(
        &bootstrap,
        &recovery,
        &candidate,
        stage,
        ios,
        |app, old, new| {
            exact_linux_api::delivery::package::compare(app, old, new)?;
            plan_decoding = "passed";
            Ok(())
        },
    ) {
        Ok(receipt) => {
            let text = format!(
                "{state} {} against recovery {} with supplied bootstrap {} (provenance unverified). \
                 Plan decoding {plan_decoding}. Comparison {}",
                receipt.target, receipt.recovery.sequence, receipt.bootstrap_sha256, receipt.comparison
            );
            Outcome {
                result: json!({
                    "state":state,"target":receipt.target,"bootstrap_sha256":receipt.bootstrap_sha256,
                    "bootstrap_provenance":"unverified","recovery":receipt.recovery,"release":receipt.release,
                    "manifest_sha256":receipt.manifest_sha256,"manifest_bytes":receipt.manifest_bytes,
                    "comparison":receipt.comparison,"plan_decoding":plan_decoding
                }),
                text,
                artifacts: receipt
                    .files
                    .into_iter()
                    .map(|(path, blob)| exact_op::Artifact {
                        path: path.display().to_string(),
                        bytes: blob.bytes,
                        revision: exact_delivery::encode_hex(blob.sha256),
                    })
                    .collect(),
                ..Outcome::default()
            }
        }
        Err(e) => refuse(format!("Update comparison refused: {e}")),
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

/// `exact symbolicate <fault-json> --symbols <archive-json>`: resolves release fault envelopes
/// offline using digest-matched sidecar symbol maps (`LLP 1209.004` D1).
pub fn symbolicate(request: &Request) -> Outcome {
    let missing =
        |message| Outcome::refused(vec![Diagnostic::new(ids::CLI_MISSING_ARGUMENT, message)]);
    let Some(fault_path) = request.target.as_deref() else {
        return missing("supply a fault record JSON path");
    };
    let Some(sym_path) = request.path("symbols") else {
        return missing("supply --symbols <archive-json>");
    };
    let resolve = || {
        let fault = read_json(&request.cwd.join(fault_path))
            .map_err(|e| format!("cannot read fault `{fault_path}`: {e}"))?;
        let archive = read_json(&sym_path)
            .map_err(|e| format!("cannot read symbols `{}`: {e}", sym_path.display()))?;
        resolve_fault(&fault, &archive).map_err(|err| format!("symbolication refused: {err:?}"))
    };
    match resolve() {
        Ok(resolved) => Outcome::new(
            serde_json::to_value(&resolved).unwrap_or_default(),
            format!("{}: {}", resolved.release_id, resolved.summary),
        ),
        Err(message) => Outcome::refused(vec![Diagnostic::new(ids::CLI_INTERNAL, message)]),
    }
}

mod migration;
pub use migration::migrate;

#[cfg(test)]
mod tests;
